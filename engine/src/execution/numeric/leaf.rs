//! Proof for the compact call ABI, after full IR and source validation.
//! No nested activation, identity-bearing slot, callee diagnostic or unwind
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

pub(in crate::execution) fn accepts(
    program: &[Instruction],
    main_slots: usize,
    functions: &[Function],
) -> bool {
    let mut calls = false;
    for instr in program {
        match instr {
            Instruction::Call { .. } => calls = true,
            Instruction::Binary { op, .. }
                if pure(*op) || matches!(op, Op::IncrementNumeric | Op::DecrementNumeric) => {}
            Instruction::Const { .. }
            | Instruction::Copy { .. }
            | Instruction::Jump { .. }
            | Instruction::JumpIfFalse { .. }
            | Instruction::Clear { .. }
            | Instruction::Emit { .. }
            | Instruction::Return { .. }
            | Instruction::Truth { .. }
            | Instruction::Presence { .. }
                if lower(instr).is_some() => {}
            _ => return false,
        }
    }
    calls && functions.iter().all(|f| eligible(f, main_slots))
}

// Each body is lowered once, even with multiple call sites. Its unreachable
// suffix was validated with the rest of the module but cannot be entered.
pub(super) fn prepare(functions: &[Function]) -> Result<(Vec<Vec<Code>>, Vec<Slot>), Error> {
    let mut bodies = Vec::new();
    bodies
        .try_reserve_exact(functions.len())
        .map_err(|_| DataError::AllocationFailed)?;
    let mut size = 0;
    for f in functions {
        size = size.max(f.slots);
        let mut code = Vec::new();
        code.try_reserve_exact(f.code.len())
            .map_err(|_| DataError::AllocationFailed)?;
        for instr in &f.code {
            code.push(lower(instr).ok_or(Error::InvalidProgram)?);
            if matches!(instr, Instruction::Return { .. }) {
                break;
            }
        }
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
