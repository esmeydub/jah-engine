//! Compact numeric execution after full validation. No identities, strings or replay.
pub(super) mod leaf;
use super::{append_float, append_integer, append_output, binary, unary, UnaryOp, DataError, Error, Instruction, Limits, Op, Value};

#[derive(Clone, Copy)]
pub(super) enum Slot { Undefined, Null, Bool(bool), Int(i64), Float(f64) }
impl Slot {
    fn from_value(v: &Value) -> Option<Self> {
        Some(match v {
            Value::Undefined => Self::Undefined,
            Value::Null => Self::Null,
            Value::Bool(x) => Self::Bool(*x),
            Value::Int(x) => Self::Int(*x),
            Value::Float(x) => Self::Float(*x),
            _ => return None,
        })
    }
    fn value(self) -> Value {
        match self {
            Self::Undefined => Value::Undefined,
            Self::Null => Value::Null,
            Self::Bool(x) => Value::Bool(x),
            Self::Int(x) => Value::Int(x),
            Self::Float(x) => Value::Float(x),
        }
    }
    #[inline(always)]
    fn truth(self) -> Result<bool, Error> {
        Ok(match self {
            Self::Undefined => return Err(Error::UndefinedSlot),
            Self::Null => false,
            Self::Bool(x) => x,
            Self::Int(x) => x != 0,
            Self::Float(x) => x != 0.0,
        })
    }
}

#[derive(Clone, Copy)]
enum Code {
    Const(usize, Slot), Copy(usize, usize),
    // Retain the original second entry for jumps into the pair and fallback.
    AddImmediate { slots: [u16; 3], immediate: i64, next: usize, jump: bool },
    Add(usize, Op, usize, usize), Less(usize, usize, usize),
    LessBranch { slots: [u16; 3], on_false: usize, on_true: usize, extra_jump: bool },
    Binary(usize, Op, usize, usize), Unary(usize, UnaryOp, usize), Truth(usize, usize, bool), Presence(usize, usize, bool), NullsafeCheck(usize, usize),
    Jump(usize), JumpIfFalse(usize, usize), Return(usize), Emit(usize), Clear(usize), UnhandledMatch, MatchFailure(usize), Call, Borrow(usize,usize),
}
fn lower(i: &Instruction) -> Option<Code> {
    Some(match i {
        Instruction::Const{dst,value} => Code::Const(*dst,Slot::from_value(value)?),
        Instruction::Copy{dst,src} => Code::Copy(*dst,*src),
        Instruction::Binary{dst,op:op @ (Op::Add | Op::IncrementNumeric),left,right} => Code::Add(*dst,*op,*left,*right),
        Instruction::Binary{dst,op:Op::Less,left,right} => Code::Less(*dst,*left,*right),
        Instruction::Binary{op:Op::Concat,..} => return None,
        Instruction::Binary{dst,op,left,right} => Code::Binary(*dst,*op,*left,*right),
        Instruction::Unary{dst,op,src} => Code::Unary(*dst,*op,*src),
        Instruction::Truth{dst,src,negate} => Code::Truth(*dst,*src,*negate),
        Instruction::Presence{dst,src,empty} => Code::Presence(*dst,*src,*empty),
        Instruction::NullsafeCheck{dst,src} => Code::NullsafeCheck(*dst,*src),
        Instruction::Jump{target} => Code::Jump(*target),
        Instruction::JumpIfFalse{src,target} => Code::JumpIfFalse(*src,*target),
        Instruction::Return{src} => Code::Return(*src),
        Instruction::UnhandledMatch => Code::UnhandledMatch,
        Instruction::MatchFailure { subject } => Code::MatchFailure(*subject),
        Instruction::Emit{src} => Code::Emit(*src),
        Instruction::Clear{slot} => Code::Clear(*slot),
        _ => return None,
    })
}
/// Fold the next conditional dispatch into its comparison. Original entries
/// stay at their IR addresses so existing jumps and diagnostic sites still work.
fn fold_branches(code: &mut [Code]) {
    for pc in 0..code.len().saturating_sub(1) {
        let Code::Less(dst, left, right) = code[pc] else { continue; };
        let Code::JumpIfFalse(condition, on_false) = code[pc + 1] else { continue; };
        if condition != dst { continue; }
        let (Ok(dst), Ok(left), Ok(right)) =
            (u16::try_from(dst), u16::try_from(left), u16::try_from(right))
        else { continue; };
        let (on_true, extra_jump) = match code.get(pc + 2) {
            Some(Code::Jump(target)) => (*target, true),
            _ => (pc + 2, false),
        };
        code[pc] = Code::LessBranch { slots: [dst, left, right], on_false, on_true, extra_jump };
    }
}

pub(super) fn eligible(program: &[Instruction]) -> bool {
    program.iter().all(|i| lower(i).is_some())
}
#[inline(always)]
fn read(slots: &[Slot], i: usize) -> Result<&Slot, Error> {
    match slots.get(i).ok_or(Error::InvalidSlot)? {
        Slot::Undefined => Err(Error::UndefinedSlot),
        v => Ok(v),
    }
}
#[inline(always)]
fn write(slots: &mut [Slot], i: usize, v: Slot) -> Result<(), Error> {
    *slots.get_mut(i).ok_or(Error::InvalidSlot)? = v;
    Ok(())
}
// All exceptional and non-specialized arithmetic uses the reference VM semantics.
#[inline(never)]
fn general_binary(op: Op, a: &Slot, b: &Slot, limit: usize) -> Result<Slot, Error> {
    let v = binary(op, &a.value(), &b.value(), limit)?;
    Slot::from_value(&v).ok_or(Error::UnsupportedValue)
}

#[inline(always)]
fn less(a: Slot, b: Slot, limit: usize) -> Result<Slot, Error> {
    match (a, b) {
        (Slot::Int(x), Slot::Int(y)) => Ok(Slot::Bool(x < y)),
        _ => general_binary(Op::Less, &a, &b, limit),
    }
}

/// Pick an operand policy before entering the dispatch loop. The strict
/// specialization keeps the compact scalar read and has no warning context.
pub(super) trait OperandPolicy {
    fn diagnostic_context(&self, _pc: usize) -> Option<super::diagnostics::Context<'_>> { None }

    fn read<'slots>(&self, slots: &'slots [Slot], slot: usize, pc: usize, output: &mut Vec<u8>, limit: usize)
        -> Result<&'slots Slot, Error>;
}

pub(super) struct Strict;

impl OperandPolicy for Strict {
    #[inline(always)]
    fn read<'slots>(&self, slots: &'slots [Slot], slot: usize, _: usize, _: &mut Vec<u8>, _: usize)
        -> Result<&'slots Slot, Error> {
        read(slots, slot)
    }
}

pub(super) struct WithWarnings<'a>(pub super::trace::Source<'a>);

impl OperandPolicy for WithWarnings<'_> {
    fn diagnostic_context(&self, pc: usize) -> Option<super::diagnostics::Context<'_>> {
        Some(super::diagnostics::Context { source: self.0, body: None, pc })
    }

    #[inline(always)]
    fn read<'slots>(&self, slots: &'slots [Slot], slot: usize, pc: usize, output: &mut Vec<u8>, limit: usize)
        -> Result<&'slots Slot, Error> {
        match slots.get(slot).ok_or(Error::InvalidSlot)? {
            Slot::Undefined => {
                super::diagnostics::Context { source: self.0, body: None, pc }
                    .undefined(slot, output, limit)?;
                Ok(&Slot::Null)
            }
            value => Ok(value),
        }
    }
}

pub(super) fn execute<P: OperandPolicy>(
    program: &[Instruction], count: usize, functions: &[super::Function], limits: Limits, output_limit: usize,
    output: &mut Vec<u8>, fault: &mut Option<(usize, Option<Value>)>, policy: P,
) -> Result<Value, Error> {
    // Pick the ABI once. With no calls, the compiler can remove the
    // continuation, scratch storage, mutable code pointer and slot swaps.
    if functions.is_empty() {
        dispatch::<P, false>(program, count, functions, limits, output_limit, output, fault, policy)
    } else {
        dispatch::<P, true>(program, count, functions, limits, output_limit, output, fault, policy)
    }
}

#[inline(never)]
fn dispatch<P: OperandPolicy, const CALLS: bool>(
    program: &[Instruction], count: usize, functions: &[super::Function], limits: Limits, output_limit: usize,
    output: &mut Vec<u8>, fault: &mut Option<(usize, Option<Value>)>, policy: P,
) -> Result<Value, Error> {
    let mut code = Vec::new();
    code.try_reserve_exact(program.len()).map_err(|_| DataError::AllocationFailed)?;
    for i in program {
        code.push(if CALLS && matches!(i, Instruction::Call { .. }) { Code::Call }
                  else if let (true,Instruction::BindAlias{dst,src})=(CALLS,i) { Code::Borrow(*dst,*src) }
                  else { lower(i).ok_or(Error::InvalidProgram)? });
    }
    fold_branches(&mut code);
    if !CALLS {
        for i in 0..code.len().saturating_sub(1) {
            let (Code::Const(tmp, Slot::Int(immediate)), Code::Add(dst, _, left, right)) =
                (code[i], code[i+1]) else { continue };
            if tmp != right || tmp == left { continue; }
            let (Ok(t), Ok(d), Ok(l)) = (u16::try_from(tmp), u16::try_from(dst), u16::try_from(left))
                else { continue };
            let (next, jump) = match code.get(i+2) {
                Some(Code::Jump(target)) => (*target, true),
                _ => (i+2, false),
            };
            code[i] = Code::AddImmediate { slots: [t,d,l], immediate, next, jump };
        }
    }
    let mut slots = Vec::new();
    slots.try_reserve_exact(count).map_err(|_| DataError::AllocationFailed)?;
    slots.resize(count, Slot::Undefined);
    let main = code.as_slice();
    let mut code = main;
    let (bodies, mut scratch) = if CALLS { leaf::prepare(functions)? } else { (Vec::new(), Vec::new()) };
    let mut locals = scratch.as_mut_slice();
    let mut slots = slots.as_mut_slice();
    let mut resume = None;
    let mut borrowed = None;
    let mut pc = 0usize;
    macro_rules! read_slot {
        ($slot:expr) => {
            policy.read(slots, $slot, pc, output, output_limit)
        };
    }
    macro_rules! read_value {
        ($slot:expr) => {
            read_slot!($slot).copied()
        };
    }
    let mut remaining = limits.steps;
    while remaining != 0 {
        remaining -= 1;
        match *code.get(pc).ok_or(Error::MissingReturn)? {
            Code::AddImmediate {slots: operands, immediate, next, jump} => {
                let [tmp,dst,left] = operands.map(usize::from);
                write(slots,tmp,Slot::Int(immediate))?;
                // On overflow or a non-integer, resume at the original Add.
                // This preserves the warning position and PHP promotion rules.
                if let Some(Slot::Int(x)) = slots.get(left) {
                    if let Some(sum) = x.checked_add(immediate) {
                        remaining = remaining.checked_sub(1 + usize::from(jump)).ok_or(Error::StepLimit)?;
                        write(slots,dst,Slot::Int(sum))?;
                        pc = next;
                        continue;
                    }
                }
            },
            Code::Const(d,v) => write(slots,d,v)?,
            Code::Copy(d,s) => { let v=read_value!(s)?; write(slots,d,v)?; },
            Code::Add(d,op,l,r) => {
                let a = read_slot!(l)?;
                let b = read_slot!(r)?;
                let value = match (a, b) {
                    (Slot::Int(x), Slot::Int(y)) => match x.checked_add(*y) {
                        Some(sum) => Slot::Int(sum),
                        None => general_binary(op, a, b, limits.string_bytes)?,
                    },
                    _ => general_binary(op, a, b, limits.string_bytes)?,
                };
                write(slots, d, value)?;
            },
            Code::Less(d,l,r) => {
                let v = less(read_value!(l)?, read_value!(r)?, limits.string_bytes)?;
                write(slots,d,v)?;
            },
            Code::LessBranch { slots: operands, on_false, on_true, extra_jump } => {
                let [dst, left, right] = operands.map(usize::from);
                let result = less(read_value!(left)?, read_value!(right)?, limits.string_bytes)?;
                write(slots, dst, result)?;
                let branch = result.truth()?;
                let extra = 1 + usize::from(branch && extra_jump);
                // Comparison and original branch instructions all pay their
                // original fuel, even though no additional dispatch is needed.
                remaining = remaining.checked_sub(extra).ok_or(Error::StepLimit)?;
                pc = if branch { on_true } else { on_false };
                continue;
            },
            Code::Binary(d,op,l,r) => {
                let a = read_slot!(l)?;
                let b = read_slot!(r)?;
                let mut result = general_binary(op, a, b, limits.string_bytes);
                if matches!(result, Err(Error::UnsupportedOperands)) && super::integer_coercion::binary_operator(op) {
                    if let Some(context) = policy.diagnostic_context(pc) {
                        let a = a.value();
                        let b = b.value();
                        let a = super::integer_coercion::operator_operand(&a, a.share(), context, output, output_limit)?;
                        let b = super::integer_coercion::operator_operand(&b, b.share(), context, output, output_limit)?;
                        result = binary(op, &a, &b, limits.string_bytes).and_then(|value| {
                            Slot::from_value(&value).ok_or(Error::UnsupportedValue)
                        });
                    }
                }
                let v = result.map_err(|error| { *fault = Some((pc, None)); error })?;
                write(slots,d,v)?;
            },
            Code::NullsafeCheck(d,s) => {
                let present = !matches!(read_value!(s)?, Slot::Null);
                write(slots,d,Slot::Bool(present))?;
            },
            Code::Presence(d,s,empty) => {
                let v=*slots.get(s).ok_or(Error::InvalidSlot)?;
                let present=!matches!(v,Slot::Undefined|Slot::Null);
                let result=if empty {!present || !v.truth()?}else{present};
                write(slots,d,Slot::Bool(result))?;
            },
            Code::Unary(d,op,s) => {
                let value = read_value!(s)?.value();
                let v = match (unary(op, &value, limits.string_bytes), &value, policy.diagnostic_context(pc)) {
                    (Err(Error::UnsupportedOperands), Value::Float(_), Some(context)) if op == UnaryOp::BitNot => {
                        let value = super::integer_coercion::operator_operand(&value, value.share(), context, output, output_limit)?;
                        unary(op, &value, limits.string_bytes)?
                    }
                    (result, _, _) => result?,
                };
                write(slots,d,Slot::from_value(&v).ok_or(Error::UnsupportedValue)?)?;
            },
            Code::Truth(d,s,negate) => { let v=read_value!(s)?.truth()?; write(slots,d,Slot::Bool(v^negate))?; },
            Code::Jump(t) => { pc=t; continue; },
            Code::JumpIfFalse(s,t) => { if !read_value!(s)?.truth()? { pc=t; continue; } },
            Code::UnhandledMatch => return Err(Error::UnhandledMatch),
            Code::MatchFailure(subject) => {
                *fault = Some((pc, Some(read_value!(subject)?.value())));
                return Err(Error::UnhandledMatch);
            },
            Code::Borrow(temp,home) => {
                let value=match slots[home] { Slot::Undefined=>Slot::Null, v=>v };
                write(slots,temp,value)?;
                borrowed=Some(home);
            },
            Code::Call if !CALLS => return Err(Error::InvalidProgram),
            Code::Call => {
                let Instruction::Call { dst, function, args } = &program[pc] else { return Err(Error::InvalidProgram); };
                // Argument diagnostics belong to the caller. Keep its slots
                // active until every by-value argument has been snapshotted.
                for (i, &arg) in args.iter().enumerate() {
                    locals[i] = read_value!(arg)?;
                }
                resume = Some((pc + 1, *dst));
                std::mem::swap(&mut slots, &mut locals);
                code = &bodies[*function];
                pc = 0;
                continue;
            }
            Code::Return(s) if !CALLS => return Ok(read_value!(s)?.value()),
            Code::Return(s) => {
                let value = read_value!(s)?;
                let Some((next, dst)) = resume.take() else { return Ok(value.value()); };
                std::mem::swap(&mut slots, &mut locals);
                if let Some(home)=borrowed.take() { write(slots,home,locals[0])?; }
                write(slots, dst, value)?;
                code = main;
                pc = next;
                continue;
            }
            Code::Emit(s) => match read_value!(s)? {
                Slot::Int(n) => append_integer(output,n,output_limit)?,
                Slot::Float(n) => append_float(output,n,output_limit)?,
                Slot::Bool(true) => append_output(output,b"1",output_limit)?,
                Slot::Bool(false) | Slot::Null => {},
                _ => return Err(Error::UnsupportedOperands),
            },
            Code::Clear(s) => write(slots,s,Slot::Undefined)?,
        }
        pc=pc.checked_add(1).ok_or(Error::InvalidTarget)?;
    }
    Err(Error::StepLimit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_slots_are_copy_and_do_not_need_drop() {
        fn require_copy<T: Copy>() {}
        require_copy::<Slot>(); require_copy::<Code>();
        assert!(!std::mem::needs_drop::<Slot>());
        assert!(!std::mem::needs_drop::<Code>());
    }
    #[test]
    fn eligibility_is_closed() {
        assert!(eligible(&[Instruction::Const{dst:0,value:Value::Int(1)},Instruction::Return{src:0}]));
        assert!(!eligible(&[Instruction::ObjectNew{dst:0}]));
        assert!(!eligible(&[Instruction::Binary{dst:0,op:Op::Concat,left:0,right:0}]));
        assert!(!eligible(&[Instruction::Const{dst:0,value:Value::Bytes(crate::ByteString::from_bytes(b"a",1).unwrap())}]));
    }
}
