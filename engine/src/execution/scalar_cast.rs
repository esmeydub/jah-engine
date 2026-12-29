//! Explicit conversions and concatenation. Keep diagnostic-producing cases
//! outside this subset; unlike implicit integer operations, casts may truncate.
use super::{ByteString, DataError, Error, Value, CastKind};
mod numeric;
use super::float_text::FloatText;
pub(super) const TOTAL_WORK: usize = 64 * 1024 * 1024;
fn charge(remaining: &mut usize, n: usize) -> Result<(), Error> {
    *remaining = remaining.checked_sub(n).ok_or(Error::ResourceLimit)?;
    Ok(())
}
// Decimal integer rendering in fixed storage. No temporary heap allocation.
struct Decimal { buf: [u8; 20], start: usize }
impl Decimal {
    fn new(n: i64) -> Self {
        let mut buf = [0;20]; let mut start = buf.len(); let mut mag = n.unsigned_abs();
        loop { start -= 1; buf[start] = b'0' + (mag % 10) as u8; mag /= 10; if mag == 0 { break; } }
        if n < 0 { start -= 1; buf[start] = b'-'; }
        Self { buf, start }
    }
    fn bytes(&self) -> &[u8] { &self.buf[self.start..] }
}
enum Text<'a> { Shared(&'a ByteString), Fixed(&'static [u8]), Integer(Decimal), Float(FloatText) }
impl<'a> Text<'a> {
    fn from_value(v: &'a Value) -> Result<Self, Error> {
        Self::with_precision(v, 14)
    }
    fn with_precision(v: &'a Value, precision: i8) -> Result<Self, Error> {
        Ok(match v {
            Value::Bytes(s) => Self::Shared(s), Value::Int(n) => Self::Integer(Decimal::new(*n)),
            Value::Float(n) => Self::Float(FloatText::render(*n,precision)?),
            Value::Bool(true) => Self::Fixed(b"1"), Value::Bool(false) | Value::Null => Self::Fixed(b""),
            _ => return Err(Error::UnsupportedOperands),
        })
    }
    fn bytes(&self) -> &[u8] { match self { Self::Shared(s) => s.as_bytes(), Self::Fixed(s) => s, Self::Integer(n) => n.bytes(), Self::Float(n) => n.bytes() } }
    fn materialize(&self, limit: usize) -> Result<ByteString, Error> {
        if let Self::Shared(s) = self {
            // Preserve result's allocation limit, not the source's different limit.
            if s.limit() == limit { return Ok(s.share()); }
        }
        Ok(ByteString::from_bytes(self.bytes(), limit)?)
    }
}
pub(super) fn string_length(value: &Value) -> Result<i64, Error> {
    let len = match value {
        Value::Bytes(bytes) => bytes.len(),
        // PHP accepts this with a deprecation. This path has no diagnostic channel yet.
        Value::Null => return Err(Error::UnsupportedOperands),
        _ => Text::from_value(value)?.bytes().len(),
    };
    i64::try_from(len).map_err(|_| Error::ResourceLimit)
}

pub(super) fn scalar_text(value: &Value, limit: usize, precision: i8) -> Result<ByteString, Error> {
    let text = Text::with_precision(value, precision)?;
    if text.bytes().len() > limit {
        return Err(DataError::LimitExceeded.into());
    }
    text.materialize(limit)
}

/// Compare borrowed scalar text under the cumulative byte-work budget.
pub(super) fn compare_strings(
    left: &Value, right: &Value, bound: Option<i64>, ignore_case: bool,
    limit: usize, remaining: &mut usize,
) -> Result<Option<i64>, Error> {
    if matches!(left, Value::Null) || matches!(right, Value::Null) {
        return Err(Error::UnsupportedOperands);
    }
    let left = Text::from_value(left)?;
    let right = Text::from_value(right)?;
    let (left, right) = (left.bytes(), right.bytes());
    if left.len() > limit || right.len() > limit {
        return Err(DataError::LimitExceeded.into());
    }
    if bound.is_some_and(|length| length < 0) {
        return Ok(None);
    }
    // Bounds larger than this platform's address space cover the full inputs.
    let bound = bound.and_then(|length| usize::try_from(length).ok()).unwrap_or(usize::MAX);
    let left = &left[..left.len().min(bound)];
    let right = &right[..right.len().min(bound)];
    let overlap = left.len().min(right.len());
    charge(remaining, overlap.checked_mul(2).and_then(|work| work.checked_add(1))
        .ok_or(Error::ResourceLimit)?)?;
    let mut pairs = left.iter().copied().zip(right.iter().copied());
    let difference = if ignore_case {
        pairs.map(|(a, b)| (a.to_ascii_lowercase(), b.to_ascii_lowercase()))
            .find(|(a, b)| a != b)
    } else {
        pairs.find(|(a, b)| a != b)
    };
    let result = match difference {
        Some((a, b)) => i64::from(a) - i64::from(b),
        None => match left.len().cmp(&right.len()) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        },
    };
    Ok(Some(result))
}

/// Encode a scalar byte string into lowercase hexadecimal in one reservation.
pub(super) fn binary_hex(
    input: &Value, limit: usize, remaining: &mut usize,
) -> Result<Value, Error> {
    // PHP emits a deprecation for null in this parameter. This scalar path
    // covers only conversions which require no diagnostic.
    if matches!(input, Value::Null) { return Err(Error::UnsupportedOperands); }
    let text = Text::from_value(input)?;
    let bytes = text.bytes();
    let size = bytes.len().checked_mul(2).ok_or(DataError::SizeOverflow)?;
    if size > limit { return Err(DataError::LimitExceeded.into()); }
    charge(remaining, size.checked_add(bytes.len()).and_then(|work| work.checked_add(1))
        .ok_or(Error::ResourceLimit)?)?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let result = ByteString::from_byte_fn(size, limit, |index| {
        let byte = bytes[index / 2];
        let nibble = if index % 2 == 0 { byte >> 4 } else { byte & 0x0f };
        HEX[usize::from(nibble)]
    })?;
    Ok(Value::Bytes(result))
}

#[inline(never)]
pub(super) fn concat(a: &Value, b: &Value, limit: usize, remaining: &mut usize) -> Result<Value, Error> {
    concat_precision(a, b, limit, remaining, 14)
}

pub(super) fn concat_precision(a: &Value, b: &Value, limit: usize, remaining: &mut usize, precision: i8) -> Result<Value, Error> {
    let x = Text::with_precision(a, precision)?; let y = Text::with_precision(b, precision)?;
    let size = x.bytes().len().checked_add(y.bytes().len()).ok_or(DataError::SizeOverflow)?;
    if size > limit { return Err(DataError::LimitExceeded.into()); }
    charge(remaining, size.checked_add(1).ok_or(Error::ResourceLimit)?)?;
    if x.bytes().is_empty() { return Ok(Value::Bytes(y.materialize(limit)?)); }
    if y.bytes().is_empty() { return Ok(Value::Bytes(x.materialize(limit)?)); }
    let mut result = ByteString::with_capacity(size, limit)?;
    result.append(x.bytes())?; result.append(y.bytes())?;
    Ok(Value::Bytes(result))
}
/// Convert borrowed scalar operands in source order. Decimal and float text
/// remain in fixed storage until the exact, bounded result is allocated.
#[inline(never)]
pub(super) fn interpolate<'a>(
    values: impl IntoIterator<Item = Result<&'a Value, Error>>,
    limit: usize,
    remaining: &mut usize,
    precision: i8,
) -> Result<Value, Error> {
    let mut texts = [const { None }; super::MAX_INTERPOLATION_PARTS];
    let mut size = 0usize;
    let mut count = 0usize;
    for value in values {
        let part = texts.get_mut(count).ok_or(Error::InvalidProgram)?;
        let text = Text::with_precision(value?, precision)?;
        size = size.checked_add(text.bytes().len()).ok_or(DataError::SizeOverflow)?;
        if size > limit { return Err(DataError::LimitExceeded.into()); }
        *part = Some(text);
        count += 1;
    }
    charge(remaining, size.checked_add(count).ok_or(Error::ResourceLimit)?)?;
    if count == 1 {
        return Ok(Value::Bytes(texts[0].as_ref().ok_or(Error::InvalidProgram)?.materialize(limit)?));
    }
    let mut result = ByteString::with_capacity(size, limit)?;
    for text in texts[..count].iter().flatten() {
        result.append(text.bytes())?;
    }
    Ok(Value::Bytes(result))
}

pub(super) fn repeat_bytes(
    source: &ByteString, times: i64, limit: usize, remaining: &mut usize,
) -> Result<ByteString, Error> {
    let size = if source.is_empty() {
        0
    } else {
        let times = usize::try_from(times).map_err(|_| Error::ResourceLimit)?;
        source.len().checked_mul(times).ok_or(Error::ResourceLimit)?
    };
    if size > limit {
        return Err(DataError::LimitExceeded.into());
    }
    charge(remaining, size.checked_add(1).ok_or(Error::ResourceLimit)?)?;
    Ok(source.repeated(size, limit)?)
}

fn checked_bytes<'a>(s: &'a ByteString, limit: usize, remaining: &mut usize) -> Result<&'a [u8], Error> {
    if s.len() > limit { return Err(Error::ResourceLimit); }
    charge(remaining, s.len().checked_add(1).ok_or(Error::ResourceLimit)?)?;
    Ok(s.as_bytes())
}
#[inline(never)]
pub(super) fn apply(kind: CastKind, v: &Value, limit: usize, remaining: &mut usize) -> Result<Value, Error> {
    apply_precision(kind, v, limit, remaining, 14)
}

pub(super) fn apply_precision(kind: CastKind, v: &Value, limit: usize, remaining: &mut usize, precision: i8) -> Result<Value, Error> {
    Ok(match kind {
        CastKind::Array|CastKind::Object=>return Err(Error::InvalidProgram),
        CastKind::String => {
            let t = Text::with_precision(v, precision)?;
            if t.bytes().len() > limit { return Err(DataError::LimitExceeded.into()); }
            charge(remaining, t.bytes().len().checked_add(1).ok_or(Error::ResourceLimit)?)?;
            Value::Bytes(t.materialize(limit)?)
        },
        CastKind::Int => Value::Int(match v {
            Value::Null => 0, Value::Bool(x) => if *x { 1 } else { 0 }, Value::Int(x) => *x,
            Value::Float(x) => super::integer_coercion::native_integer(*x),
            Value::Bytes(s) => numeric::string_integer(checked_bytes(s,limit,remaining)?)?,
            Value::Array(a) => if a.is_empty() { 0 } else { 1 },
            _ => return Err(Error::UnsupportedOperands),
        }),
        CastKind::Float => Value::Float(match v {
            Value::Null => 0.0, Value::Bool(x) => if *x { 1.0 } else { 0.0 },
            Value::Int(x) => *x as f64, Value::Float(x) => *x,
            Value::Bytes(s) => numeric::string_float(checked_bytes(s,limit,remaining)?)?,
            Value::Array(a) => if a.is_empty() { 0.0 } else { 1.0 },
            _ => return Err(Error::UnsupportedOperands),
        }),
    })
}
