//! PHP binary-string bit operations: never interpret bytes as UTF-8 or coerce mixed types.
use super::{ByteString, Error, Op, Value};

pub(super) fn complement(value: &ByteString, limit: usize) -> Result<Value, Error> {
    let bytes = value.as_bytes();
    Ok(Value::Bytes(ByteString::from_byte_fn(bytes.len(), limit, |i| !bytes[i])?))
}

pub(super) fn binary(op: Op, left: &ByteString, right: &ByteString, limit: usize) -> Result<Value, Error> {
    let a = left.as_bytes();
    let b = right.as_bytes();
    let common = a.len().min(b.len());
    let result = match op {
        Op::BitAnd => ByteString::from_byte_fn(common, limit, |i| a[i] & b[i])?,
        Op::BitXor => ByteString::from_byte_fn(common, limit, |i| a[i] ^ b[i])?,
        Op::BitOr => ByteString::from_byte_fn(a.len().max(b.len()), limit, |i| {
            a.get(i).copied().unwrap_or(0) | b.get(i).copied().unwrap_or(0)
        })?,
        _ => return Err(Error::UnsupportedOperands),
    };
    Ok(Value::Bytes(result))
}
