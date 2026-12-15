//! Cumulative logical input-byte admission for implicit numeric conversion
//! and binary string operations. Distinct from cast, comparison and update budgets.
use super::{Error, Op, Value};
pub(super) const TOTAL_WORK: usize = 64 * 1024 * 1024;

fn charge(n: usize, remaining: &mut usize) -> Result<(), Error> {
    let work = n.checked_add(1).ok_or(Error::ResourceLimit)?;
    *remaining = remaining.checked_sub(work).ok_or(Error::ResourceLimit)?;
    Ok(())
}
#[inline]
pub(super) fn unary(v: &Value, remaining: &mut usize) -> Result<(), Error> {
    // Every current unary opcode on bytes scans or materializes bytes.
    if let Value::Bytes(s) = v { charge(s.len(), remaining)?; }
    Ok(())
}
#[inline]
pub(super) fn binary(op: Op, a: &Value, b: &Value, remaining: &mut usize) -> Result<(), Error> {
    if !matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Pow | Op::Mod | Op::BitAnd | Op::BitOr | Op::BitXor | Op::ShiftLeft | Op::ShiftRight) { return Ok(()); }
    numeric_pair(a, b, remaining)
}

#[inline]
pub(super) fn numeric_pair(a: &Value, b: &Value, remaining: &mut usize) -> Result<(), Error> {
    let n = match (a,b) {
        (Value::Bytes(x), Value::Bytes(y)) => x.len().checked_add(y.len()).ok_or(Error::ResourceLimit)?,
        (Value::Bytes(x), _) | (_, Value::Bytes(x)) => x.len(),
        _ => return Ok(()),
    };
    charge(n, remaining)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ByteString;
    fn bytes(s: &[u8]) -> Value { Value::Bytes(ByteString::from_bytes(s,s.len()).unwrap()) }
    #[test] fn atomic_boundary() {
        let a=bytes(b"123"); let b=bytes(b"45"); let mut r=10;
        binary(Op::Add,&a,&b,&mut r).unwrap(); assert_eq!(r,4);
        unary(&a,&mut r).unwrap(); assert_eq!(r,0);
        assert_eq!(binary(Op::BitOr,&a,&b,&mut r),Err(Error::ResourceLimit)); assert_eq!(r,0);
    }
    #[test] fn domains() {
        let a=bytes(b"12"); let b=Value::Int(1); let mut r=3;
        for op in [Op::Concat,Op::LooseEq,Op::StrictEq,Op::IncrementNumeric,Op::DecrementNumeric] { binary(op,&a,&b,&mut r).unwrap(); }
        binary(Op::Add,&b,&b,&mut r).unwrap(); unary(&b,&mut r).unwrap(); assert_eq!(r,3);
        binary(Op::ShiftLeft,&b,&a,&mut r).unwrap(); assert_eq!(r,0);
    }
    #[test] fn empty_strings_cost_one() {
        let a=bytes(b""); let mut r=2;
        binary(Op::BitAnd,&a,&a,&mut r).unwrap(); unary(&a,&mut r).unwrap(); assert_eq!(r,0);
    }
}
