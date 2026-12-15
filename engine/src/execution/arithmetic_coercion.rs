//! Numeric-context conversions only, with no modification of source values.
//! The diagnostic interpreter may recover leading numeric strings with E_WARNING.
use super::{numeric_string::{classify, NumericString}, Error, Number, Value};
#[inline(never)]
pub(super) fn number(v: &Value, limit: usize) -> Result<Number, Error> {
    match v {
        Value::Int(x) => Ok(Number::Int(*x)),
        Value::Float(x) => Ok(Number::Float(*x)),
        Value::Null => Ok(Number::Int(0)),
        Value::Bool(x) => Ok(Number::Int(if *x { 1 } else { 0 })),
        Value::Bytes(s) => {
            if s.len() > limit { return Err(Error::ResourceLimit); }
            match classify(s.as_bytes()).ok_or(Error::UnsupportedOperands)? {
                NumericString::Int(x) => Ok(Number::Int(x)),
                NumericString::Float { value, .. } => Ok(Number::Float(value)),
            }
        },
        _ => Err(Error::UnsupportedOperands),
    }
}

/// Convert a byte operand for the PHP diagnostic path. Preserve the original
/// operand for exception messages and let the ordinary operator handle numbers.
pub(super) fn diagnostic_operand(
    value: &Value, limit: usize, mut warn: impl FnMut() -> Result<(), Error>,
) -> Result<Value, Error> {
    let Value::Bytes(bytes) = value else { return Ok(value.share()); };
    if bytes.len() > limit { return Err(Error::ResourceLimit); }
    let (number, trailing) = super::numeric_string::classify_arithmetic(bytes.as_bytes())
        .ok_or(Error::UnsupportedOperands)?;
    if trailing { warn()?; }
    Ok(match number {
        NumericString::Int(value) => Value::Int(value),
        NumericString::Float { value, .. } => Value::Float(value),
    })
}
