//! Logical byte-work admission for top-level scalar comparisons in the general VM.
//! Structural comparisons already charge their own traversal to the same counter.
use super::{Error, Op, Value};

const PER_COMPARISON: usize = 4 * 1024 * 1024;

#[inline]
pub(super) fn charge(op: Op, a: &Value, b: &Value, total: &mut usize) -> Result<(), Error> {
    // Non-string numeric comparisons, and truth/length-only comparisons,
    // do not scan string contents. Leave them on their original path.
    let bytes = match (op, a, b) {
        (Op::StrictEq | Op::StrictNe, Value::Bytes(x), Value::Bytes(y)) => Some(x.len().max(y.len())),
        (Op::LooseEq | Op::LooseNe | Op::Spaceship | Op::Less | Op::LessEq | Op::Greater | Op::GreaterEq, x, y) => match (x,y) {
            (Value::Bytes(x), Value::Bytes(y)) => Some(x.len().checked_add(y.len()).ok_or(Error::ResourceLimit)?),
            (Value::Bytes(x), Value::Int(_) | Value::Float(_)) | (Value::Int(_) | Value::Float(_), Value::Bytes(x)) => Some(x.len()),
            _ => None,
        },
        _ => None,
    };
    if let Some(n) = bytes {
        let work = n.checked_add(1).ok_or(Error::ResourceLimit)?;
        if work > PER_COMPARISON { return Err(Error::ResourceLimit); }
        *total = total.checked_sub(work).ok_or(Error::ResourceLimit)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ByteString;
    fn bytes(s:&[u8])->Value { Value::Bytes(ByteString::from_bytes(s,s.len()).unwrap()) }
    #[test] fn exact_boundary_and_failed_charge() {
        let a=bytes(b"123"); let b=bytes(b"0123"); let mut total=8;
        charge(Op::LooseEq,&a,&b,&mut total).unwrap(); assert_eq!(total,0);
        assert_eq!(charge(Op::StrictEq,&a,&b,&mut total),Err(Error::ResourceLimit));
        assert_eq!(total,0);
        let mut total=5; charge(Op::StrictEq,&a,&b,&mut total).unwrap(); assert_eq!(total,0);
    }
    #[test] fn domain_and_direction() {
        let a=bytes(b"123"); let b=Value::Int(123); let mut total=8;
        charge(Op::Less,&a,&b,&mut total).unwrap(); charge(Op::Greater,&b,&a,&mut total).unwrap(); assert_eq!(total,0);
        for op in [Op::StrictEq,Op::Add,Op::Concat] { charge(op,&a,&b,&mut total).unwrap(); }
        charge(Op::LooseEq,&a,&Value::Bool(true),&mut total).unwrap();
        charge(Op::LooseEq,&Value::Null,&a,&mut total).unwrap(); assert_eq!(total,0);
    }
    #[test] fn individual_budget() {
        let n=PER_COMPARISON; let a=bytes(&vec![b'x';n]); let mut total=usize::MAX;
        assert_eq!(charge(Op::StrictEq,&a,&a,&mut total),Err(Error::ResourceLimit));
        assert_eq!(total,usize::MAX);
    }
}
