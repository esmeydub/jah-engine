//! Proof for the compact call ABI, after full IR and source validation.
//! No escaping identity, callee diagnostic or unwind
//! can be observed. A failed proof selects the ordinary VM before execution.
use super::{lower, Code, DataError, Error, Instruction, Op, Slot};
use crate::execution::{Function, MAX_ACTIVE_SLOTS};

const MAX_LOCALS: usize = 64;

fn pure(op: Op) -> bool {
    matches!(
        op,
        Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Less
            | Op::LessEq
            | Op::Greater
            | Op::GreaterEq
            | Op::StrictEq
            | Op::StrictNe
            | Op::LooseEq
            | Op::LooseNe
            | Op::Spaceship
    )
}

// A scratch register may contain bytes from an earlier invocation, but no
// instruction may inspect its value until this activation has defined it.
// Straight-line bodies need only a single definite-assignment pass.
fn eligible(f: &Function, main_slots: usize) -> bool {
    if f.ref_mask != 0
        || f.slots > MAX_LOCALS
        || f.params > f.slots
        || main_slots > MAX_ACTIVE_SLOTS - f.slots
    {
        return false;
    }
    let mut defined = [false; MAX_LOCALS];
    defined[..f.params].fill(true);
    for instr in &f.code {
        let dst = match instr {
            Instruction::Const { dst, value } if Slot::from_value(value).is_some() => *dst,
            Instruction::Copy { dst, src } if defined[*src] => *dst,
            Instruction::Binary {
                dst,
                op,
                left,
                right,
            } if pure(*op) && defined[*left] && defined[*right] => *dst,
            Instruction::Clear { slot } => {
                defined[*slot] = false;
                continue;
            }
            Instruction::Return { src } => return defined[*src],
            _ => return false,
        };
        defined[dst] = true;
    }
    false
}

// Flatten bounded direct calls into disjoint scratch ranges. A parameter
// transfer replaces Call and a result transfer replaces Return, preserving
// one dispatch per original instruction. The same walk proves and emits.
fn expand(
    fs: &[Function],
    index: usize,
    base: usize,
    result: Option<usize>,
    depth: usize,
    fuel: &mut usize,
    emit: &mut impl FnMut(Code, usize) -> bool,
) -> Option<()> {
    let f = fs.get(index)?;
    let end = base.checked_add(f.slots)?;
    if depth > 8
        || end > MAX_ACTIVE_SLOTS
        || f.slots > MAX_LOCALS
        || f.params > f.slots
        || (f.ref_mask != 0 && (depth != 1 || f.ref_mask != 1 || f.params != 1))
    {
        return None;
    }
    let mut defined = [false; MAX_LOCALS];
    defined[..f.params].fill(true);
    for i in &f.code {
        *fuel = fuel.checked_sub(1)?;
        let (dst, code) = match i {
            Instruction::Const { dst, value } => {
                (*dst, Code::Const(base + dst, Slot::from_value(value)?))
            }
            Instruction::Copy { dst, src } if defined[*src] => {
                (*dst, Code::Copy(base + dst, base + src))
            }
            Instruction::Clear { slot } if *slot != 0 || f.ref_mask == 0 => {
                defined[*slot] = false;
                if !emit(Code::Clear(base + slot), end) {
                    return None;
                }
                continue;
            }
            Instruction::Binary {
                dst,
                op,
                left,
                right,
            } if (pure(*op) || matches!(op, Op::IncrementNumeric))
                && defined[*left]
                && defined[*right] =>
            {
                (
                    *dst,
                    lower(&Instruction::Binary {
                        dst: base + dst,
                        op: *op,
                        left: base + left,
                        right: base + right,
                    })?,
                )
            }
            Instruction::Call {
                dst,
                function,
                args,
            } if args.len() == 1 && defined[args[0]] && fs.get(*function)?.params == 1 => {
                if !emit(Code::Copy(end, base + args[0]), end) {
                    return None;
                }
                expand(fs, *function, end, Some(base + dst), depth + 1, fuel, emit)?;
                defined[*dst] = true;
                continue;
            }
            Instruction::Return { src } if defined[*src] => {
                return emit(
                    match result {
                        Some(dst) => Code::Copy(dst, base + src),
                        None => Code::Return(base + src),
                    },
                    end,
                )
                .then_some(())
            }
            _ => return None,
        };
        if !emit(code, end) {
            return None;
        }
        defined[dst] = true;
    }
    None
}

fn borrowed(program: &[Instruction], pc: usize, fs: &[Function]) -> bool {
    let Some(
        [Instruction::BindAlias { dst: temp, src }, Instruction::Call {
            dst,
            function,
            args,
        }, Instruction::Clear { slot }],
    ) = program.get(pc..pc + 3)
    else {
        return false;
    };
    src != temp
        && dst != temp
        && dst != src
        && temp == slot
        && args.as_slice() == [*temp]
        && fs[*function].ref_mask == 1
}

pub(in crate::execution) fn accepts(
    program: &[Instruction],
    main_slots: usize,
    functions: &[Function],
) -> bool {
    let mut calls = false;
    let mut home = None;
    for (pc, instr) in program.iter().enumerate() {
        match instr {
            Instruction::Call { function, .. } => {
                if functions[*function].ref_mask != 0
                    && (pc == 0 || !borrowed(program, pc - 1, functions))
                {
                    return false;
                }
                calls = true;
            }
            Instruction::BindAlias { src, .. } if borrowed(program, pc, functions) => {
                if home.replace(*src).is_some_and(|h| h != *src) {
                    return false;
                }
            }
            Instruction::Jump { target } | Instruction::JumpIfFalse { target, .. } => {
                // No branch can enter an active borrow.
                if (1..=2).any(|n| {
                    target.checked_sub(n).is_some_and(|p| {
                        matches!(program.get(p), Some(Instruction::BindAlias { .. }))
                    })
                }) {
                    return false;
                }
            }
            Instruction::Binary { op, .. }
                if pure(*op) || matches!(op, Op::IncrementNumeric | Op::DecrementNumeric) => {}
            Instruction::Const { .. }
            | Instruction::Copy { .. }
            | Instruction::Clear { .. }
            | Instruction::Emit { .. }
            | Instruction::Return { .. }
            | Instruction::Truth { .. }
            | Instruction::Presence { .. }
                if lower(instr).is_some() => {}
            _ => return false,
        }
    }
    if let Some(h) = home {
        if program
            .iter()
            .any(|i| matches!(i,Instruction::Clear{slot} if *slot==h))
        {
            return false;
        }
    }
    let mut fuel = 8192;
    calls
        && functions.iter().enumerate().all(|(i, f)| {
            eligible(f, main_slots)
                || expand(functions, i, main_slots, None, 1, &mut fuel, &mut |_, _| {
                    true
                })
                .is_some()
        })
}

// Each body is lowered once, even with multiple call sites. Its unreachable
// suffix was validated with the rest of the module but cannot be entered.
pub(super) fn prepare(functions: &[Function]) -> Result<(Vec<Vec<Code>>, Vec<Slot>), Error> {
    let mut bodies = Vec::new();
    bodies
        .try_reserve_exact(functions.len())
        .map_err(|_| DataError::AllocationFailed)?;
    let mut size = 0;
    for (index, f) in functions.iter().enumerate() {
        size = size.max(f.slots);
        let mut code = Vec::new();
        let mut fuel = usize::MAX;
        expand(functions, index, 0, None, 1, &mut fuel, &mut |op, end| {
            size = size.max(end);
            if code.try_reserve(1).is_err() {
                return false;
            }
            code.push(op);
            true
        })
        .ok_or(DataError::AllocationFailed)?;
        bodies.push(code);
    }
    let mut scratch = Vec::new();
    scratch
        .try_reserve_exact(size)
        .map_err(|_| DataError::AllocationFailed)?;
    scratch.resize(size, Slot::Undefined);
    Ok((bodies, scratch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;
    use Instruction as I;
    fn body(code: Vec<I>) -> Function {
        Function {
            params: 1,
            slots: 3,
            ref_mask: 0,
            code,
        }
    }
    #[test]
    fn accepts_initialized_arithmetic_only() {
        let mut f = body(vec![
            I::Const {
                dst: 1,
                value: Value::Int(2),
            },
            I::Binary {
                dst: 2,
                op: Op::Mul,
                left: 0,
                right: 1,
            },
            I::Return { src: 2 },
        ]);
        assert!(eligible(&f, MAX_ACTIVE_SLOTS - 3));
        assert!(!eligible(&f, MAX_ACTIVE_SLOTS - 2));
        f.ref_mask = 1;
        assert!(!eligible(&f, 0));
    }
    #[test]
    fn no_stale_slots_or_visible_effects() {
        for op in [
            I::Clear { slot: 0 },
            I::Copy { dst: 0, src: 2 },
            I::Emit { src: 0 },
            I::Jump { target: 1 },
            I::Call {
                dst: 0,
                function: 0,
                args: vec![0],
            },
            I::Binary {
                dst: 0,
                op: Op::Div,
                left: 0,
                right: 0,
            },
        ] {
            assert!(!eligible(&body(vec![op, I::Return { src: 0 }]), 1));
        }
    }
}
