//! Diagnostic-free scalar updates of numeric strings and ASCII alphanumerics.
use super::{diagnostics::Context, numeric_string::{classify, NumericString}, ByteString, Error, Value};

// Logical input bytes (+ potential carry byte), shared across frames in one VM.
// Not a global allocation or physical CPU-time limit.
pub(super) const TOTAL_WORK: usize = 64 * 1024 * 1024;
pub(super) fn charge(remaining: &mut usize, len: usize) -> Result<(), Error> {
    *remaining = remaining.checked_sub(len.checked_add(1).ok_or(Error::ResourceLimit)?)
        .ok_or(Error::ResourceLimit)?;
    Ok(())
}

#[inline(never)]
pub(super) fn update(s: &ByteString, increment: bool, limit: usize) -> Result<Value, Error> {
    let raw = s.as_bytes();
    if raw.len() > limit { return Err(Error::ResourceLimit); }
    if let Some(n) = classify(raw) {
        return Ok(match n {
            NumericString::Int(x) => {
                let next = if increment { x.checked_add(1) } else { x.checked_sub(1) };
                next.map(Value::Int).unwrap_or_else(|| Value::Float(if increment { x as f64 + 1.0 } else { x as f64 - 1.0 }))
            },
            NumericString::Float { value, .. } => Value::Float(if increment { value + 1.0 } else { value - 1.0 }),
        });
    }
    // PHP 8.4 permits legacy ASCII alphanumeric increment without a diagnostic.
    // Empty, non-alphanumeric and nonnumeric decrement need diagnostics.
    if !increment || raw.is_empty() || !raw.iter().all(u8::is_ascii_alphanumeric) {
        return Err(Error::UnsupportedOperands);
    }
    increment_suffix(s, 0, limit)
}

/// Diagnostic cases have already failed strict conversion. Carry stops at
/// the first byte outside the trailing ASCII alphanumeric run.
pub(super) fn diagnostic_update(
    s: &ByteString, increment: bool, limit: usize, context: Context<'_>,
    output: &mut Vec<u8>, output_limit: usize,
) -> Result<Value, Error> {
    context.string_update_deprecation(output,output_limit,message(s,increment))?;
    after_diagnostic(s,increment,limit)
}
pub(super) fn message(s:&ByteString,increment:bool)->&'static [u8] {
    if increment { b"Increment on non-alphanumeric string is deprecated" }
    else if s.as_bytes().is_empty() { b"Decrement on empty string is deprecated as non-numeric" }
    else { b"Decrement on non-numeric string has no effect and is deprecated" }
}
pub(super) fn after_diagnostic(s:&ByteString,increment:bool,limit:usize)->Result<Value,Error>{
    let raw=s.as_bytes();
    if increment {
        if raw.is_empty() { return Ok(Value::Bytes(ByteString::from_bytes(b"1", limit)?)); }
        let start = raw.iter().rposition(|byte| !byte.is_ascii_alphanumeric()).map_or(0, |index| index + 1);
        if start == raw.len() { return Ok(Value::Bytes(s.share())); }
        return increment_suffix(s, start, limit);
    }
    if raw.is_empty() {

        return Ok(Value::Int(-1));
    }

    Ok(Value::Bytes(s.share()))
}

fn increment_suffix(s: &ByteString, start: usize, limit: usize) -> Result<Value, Error> {
    let raw = s.as_bytes();
    let pivot = raw[start..].iter().rposition(|&b| !matches!(b,b'9'|b'z'|b'Z')).map(|index| start + index);
    let rollover = |b| match b { b'9'=>b'0', b'z'=>b'a', b'Z'=>b'A', _=>b };
    if let Some(pos) = pivot {
        return Ok(Value::Bytes(ByteString::from_byte_fn(raw.len(),limit,|i| {
            if i < pos { raw[i] } else if i == pos { raw[i] + 1 } else { rollover(raw[i]) }
        })?));
    }
    if start != 0 {
        return Ok(Value::Bytes(ByteString::from_byte_fn(raw.len(), limit, |index| {
            if index < start { raw[index] } else { rollover(raw[index]) }
        })?));
    }
    let len = raw.len().checked_add(1).ok_or(Error::ResourceLimit)?;
    if len > limit { return Err(Error::ResourceLimit); }
    let first = match raw[0] { b'9'=>b'1', b'z'=>b'a', b'Z'=>b'A', _=>return Err(Error::UnsupportedOperands) };
    Ok(Value::Bytes(ByteString::from_byte_fn(len,limit,|i| {
        if i == 0 { first } else { rollover(raw[i-1]) }
    })?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn budget_exact_boundary() {
        let mut n=5;
        charge(&mut n,4).unwrap(); assert_eq!(n,0);
        assert_eq!(charge(&mut n,0),Err(Error::ResourceLimit));
        assert_eq!(charge(&mut n,usize::MAX),Err(Error::ResourceLimit));
    }
}
