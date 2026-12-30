//! Binary string indexing, restricted to integer offsets and complete integer
//! strings. Diagnostic-producing cases remain outside this subset.
use super::{Error, Value, ByteString, numeric_string::{self, NumericString}, string_operation_work};

fn index(key: &Value, limit: usize, remaining: &mut usize) -> Result<i64, Error> {
    Ok(match key {
        Value::Int(n) => *n,
        Value::Bytes(k) => {
            if k.len() > limit { return Err(Error::ResourceLimit); }
            string_operation_work::unary(key, remaining)?;
            match numeric_string::classify(k.as_bytes()) {
                Some(NumericString::Int(n)) => n,
                _ => return Err(Error::UnsupportedOperands),
            }
        },
        _ => return Err(Error::UnsupportedOperands),
    })
}
pub(super) enum OffsetRead {
    Present(ByteString),
    Missing(i64),
}

/// Immutable byte results shared by ordinary and quiet reads in this request.
pub(super) struct ReadCache([Option<ByteString>; 256]);

impl ReadCache {
    pub(super) fn new() -> Self { Self([const { None }; 256]) }

    fn byte(&mut self, byte: u8, limit: usize) -> Result<ByteString, Error> {
        let entry = &mut self.0[usize::from(byte)];
        if let Some(value) = entry { return Ok(value.share()); }
        let value = ByteString::from_bytes(&[byte], limit)?;
        *entry = Some(value.share());
        Ok(value)
    }
}

#[inline(never)]
pub(super) fn read(
    s: &ByteString, key: &Value, limit: usize, remaining: &mut usize, cache: &mut ReadCache,
) -> Result<OffsetRead, Error> {
    let index = index(key,limit,remaining)?;
    let position = if index < 0 {
        usize::try_from(index.unsigned_abs()).ok().and_then(|distance| s.len().checked_sub(distance))
    } else { usize::try_from(index).ok() };
    let Some(byte) = position.and_then(|p| s.as_bytes().get(p)) else {
        return Ok(OffsetRead::Missing(index));
    };
    if limit == 0 { return Err(Error::ResourceLimit); }
    if s.len() == 1 && s.limit() == limit { return Ok(OffsetRead::Present(s.share())); }
    Ok(OffsetRead::Present(cache.byte(*byte, limit)?))
}

pub(super) fn rhs_byte(rhs:&Value)->Result<u8,Error>{
    Ok(match rhs {
        Value::Bytes(b) => match b.as_bytes() { [byte] => *byte, _ => return Err(Error::UnsupportedOperands) },
        Value::Int(n) if (0..=9).contains(n) => b'0' + *n as u8,
        Value::Bool(true) => b'1',
        _ => return Err(Error::UnsupportedOperands),
    })
}

pub(super) fn before_start(bytes: &ByteString, index: i64) -> bool {
    index < 0 && index.unsigned_abs() > bytes.len() as u64
}

pub(super) struct DiagnosticRhs {
    pub(super) first_byte: Option<ByteString>,
    pub(super) truncated: bool,
    pub(super) array_cast: bool,
}

pub(super) fn diagnostic_rhs(value: &Value, limit: usize, precision: i8) -> Result<DiagnosticRhs, Error> {
    let array_cast = matches!(value, Value::Array(_));
    let text = if array_cast {
        ByteString::from_bytes(b"Array", limit)?
    } else {
        super::scalar_cast::scalar_text(value, limit, precision)?
    };
    let first_byte = text.as_bytes().first()
        .map(|byte| ByteString::from_bytes(&[*byte], limit)).transpose()?;
    Ok(DiagnosticRhs { first_byte, truncated: text.len() > 1, array_cast })
}

/// Only exact one-byte RHS (including diagnostic-free scalar conversion).
/// Reject unsupported diagnostics before altering the destination.
pub(super) fn write(s: &mut ByteString, key: &Value, rhs: &Value, limit: usize, remaining: &mut usize) -> Result<(), Error> {
    let index = index(key,limit,remaining)?;
    let position = if index < 0 {
        usize::try_from(index.unsigned_abs()).ok().and_then(|n| s.len().checked_sub(n)).ok_or(Error::MissingStringOffset)?
    } else { usize::try_from(index).map_err(|_|Error::ResourceLimit)? };
    let end=position.checked_add(1).ok_or(Error::ResourceLimit)?;
    if end > limit || end > s.limit() || s.len() > limit {return Err(Error::ResourceLimit);}
    let byte=rhs_byte(rhs)?;
    let work=s.offset_write_work(position)?;
    *remaining=remaining.checked_sub(work).ok_or(Error::ResourceLimit)?;
    s.write_offset(position,byte)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(s:&[u8],limit:usize)->ByteString {ByteString::from_bytes(s,limit).unwrap()}
    #[test] fn exclusive_and_shared_work() {
        let mut s=bytes(b"abc",8);let rhs=Value::Bytes(bytes(b"x",8));let mut remaining=1;
        write(&mut s,&Value::Int(0),&rhs,8,&mut remaining).unwrap();assert_eq!(remaining,0);assert_eq!(s.as_bytes(),b"xbc");
        let original=s.share();let mut remaining=3;
        assert_eq!(write(&mut s,&Value::Int(1),&rhs,8,&mut remaining),Err(Error::ResourceLimit));assert!(s.shares_storage(&original));assert_eq!(remaining,3);
        remaining=4;write(&mut s,&Value::Int(1),&rhs,8,&mut remaining).unwrap();assert_eq!(remaining,0);assert_eq!(original.as_bytes(),b"xbc");assert_eq!(s.as_bytes(),b"xxc");
    }
    #[test] fn growth_and_invalid_rhs() {
        let mut s=bytes(b"ab",5);let original=s.share();let mut remaining=6;
        write(&mut s,&Value::Int(4),&Value::Int(7),5,&mut remaining).unwrap();assert_eq!(remaining,0);assert_eq!(s.as_bytes(),b"ab  7");assert_eq!(original.as_bytes(),b"ab");
        let mut remaining=100;assert_eq!(write(&mut s,&Value::Int(5),&Value::Int(7),5,&mut remaining),Err(Error::ResourceLimit));assert_eq!(write(&mut s,&Value::Int(1),&Value::Int(10),5,&mut remaining),Err(Error::UnsupportedOperands));assert_eq!(s.as_bytes(),b"ab  7");assert_eq!(remaining,100);
    }
}
