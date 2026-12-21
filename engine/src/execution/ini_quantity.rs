//! Integer quantities with optional base prefixes and binary scale suffixes.
use super::{ByteString, Error};

#[derive(Clone, Copy)]
enum Diagnostic {
    Prefix,
    MissingDigits,
    InvalidDigits,
    UnknownMultiplier,
    TrailingBytes,
    Overflow,
}

pub(super) struct Quantity<'a> {
    pub value: i64,
    diagnostic: Option<Diagnostic>,
    input: &'a [u8],
    recognized: &'a [u8],
    multiplier: Option<u8>,
}

fn whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn scale(byte: u8) -> Option<u64> {
    match byte.to_ascii_lowercase() {
        b'k' => Some(1 << 10),
        b'm' => Some(1 << 20),
        b'g' => Some(1 << 30),
        _ => None,
    }
}

pub(super) fn parse<'a>(input: &'a [u8], work: &mut usize) -> Result<Quantity<'a>, Error> {
    *work = work
        .checked_sub(input.len().saturating_mul(4).saturating_add(1))
        .ok_or(Error::ResourceLimit)?;
    let mut result = Quantity {
        value: 0,
        diagnostic: None,
        input,
        recognized: b"",
        multiplier: None,
    };
    let left = input
        .iter()
        .position(|&b| !whitespace(b))
        .unwrap_or(input.len());
    if left == input.len() {
        return Ok(result);
    }
    let right = input
        .iter()
        .rposition(|&b| !whitespace(b))
        .ok_or(Error::InvalidProgram)?
        + 1;
    let negative = input[left] == b'-';
    let start = left + usize::from(matches!(input[left], b'-' | b'+'));
    let digits = &input[start..right];
    let (radix, prefix) = match digits {
        [b'0', b'x' | b'X', ..] => (16u64, 2usize),
        [b'0', b'b' | b'B', ..] => (2, 2),
        [b'0', b'o' | b'O', ..] => (8, 2),
        [b'0', second, ..]
            if (second.is_ascii_alphabetic() || whitespace(*second))
                && scale(*second).is_none() =>
        {
            result.recognized = &digits[..2];
            result.diagnostic = Some(Diagnostic::Prefix);
            return Ok(result);
        }
        [b'0', ..] => (8, 0),
        _ => (10, 0),
    };
    let mut rest = &digits[prefix..];
    let accepts_digit = |b: u8| char::from(b).to_digit(radix as u32);
    if prefix != 0
        && (rest.is_empty()
            || rest
                .first()
                .is_some_and(|&b| whitespace(b) || matches!(b, b'+' | b'-' | b'_'))
            || (radix == 16 && (rest.starts_with(b"0x") || rest.starts_with(b"0X"))))
    {
        result.diagnostic = Some(Diagnostic::MissingDigits);
        return Ok(result);
    }
    let mut magnitude = 0u64;
    let mut consumed = 0usize;
    let mut saturated = false;
    while let Some(digit) = rest.first().and_then(|&b| accepts_digit(b)) {
        let next = magnitude
            .checked_mul(radix)
            .and_then(|n| n.checked_add(u64::from(digit)));
        saturated |= next.is_none();
        magnitude = next.unwrap_or(u64::MAX);
        rest = &rest[1..];
        consumed += 1;
    }
    if consumed == 0 {
        result.diagnostic = Some(Diagnostic::InvalidDigits);
        return Ok(result);
    }
    let number = if negative && !saturated {
        magnitude.wrapping_neg()
    } else {
        magnitude
    };
    result.value = number as i64;
    let overflow = saturated || magnitude > i64::MAX as u64 + u64::from(negative);
    if rest.is_empty() {
        result.diagnostic = overflow.then_some(Diagnostic::Overflow);
    } else {
        let multiplier = *rest.last().ok_or(Error::InvalidProgram)?;
        let before = rest[..rest.len() - 1]
            .iter()
            .take_while(|&&b| whitespace(b))
            .count();
        result.recognized = &input[..start + prefix + consumed + before];
        if let Some(scale) = scale(multiplier) {
            result.value = result.value.wrapping_mul(scale as i64);
            if before + 1 != rest.len() {
                result.diagnostic = Some(Diagnostic::TrailingBytes);
                result.multiplier = Some(multiplier);
            } else if overflow || magnitude > (i64::MAX as u64 + u64::from(negative)) / scale {
                result.diagnostic = Some(Diagnostic::Overflow);
            }
        } else {
            result.diagnostic = Some(Diagnostic::UnknownMultiplier);
            result.multiplier = Some(multiplier);
        }
    }
    Ok(result)
}

fn escaped(input: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let mut output = Vec::new();
    const HEX: &[u8] = b"0123456789ABCDEF";
    let size = input
        .iter()
        .try_fold(0usize, |size, &b| {
            size.checked_add(match b {
                b'\n' | b'\r' | b'\t' | b'\\' | 0x0b | 0x0c => 2,
                32..=126 => 1,
                _ => 4,
            })
        })
        .ok_or(Error::ResourceLimit)?;
    crate::memory::reserve(&mut output, size, limit)?;
    for &byte in input {
        let literal = match byte {
            b'\n' => b"\\n".as_slice(),
            b'\r' => b"\\r",
            b'\t' => b"\\t",
            0x0b => b"\\v",
            0x0c => b"\\f",
            b'\\' => b"\\\\",
            32..=126 => {
                output.push(byte);
                continue;
            }
            _ => {
                output.extend_from_slice(&[
                    b'\\',
                    b'x',
                    HEX[usize::from(byte >> 4)],
                    HEX[usize::from(byte & 15)],
                ]);
                continue;
            }
        };
        output.extend_from_slice(literal);
    }
    Ok(output)
}

impl Quantity<'_> {
    pub(super) fn warning(&self, limit: usize) -> Result<Option<ByteString>, Error> {
        let Some(diagnostic) = self.diagnostic else {
            return Ok(None);
        };
        let suffix = b"\" for backwards compatibility";
        let input = escaped(self.input, limit)?;
        let recognized = escaped(self.recognized, limit)?;
        let multiplier = escaped(self.multiplier.as_slice(), limit)?;
        let parts: &[&[u8]] = match diagnostic {
            Diagnostic::Prefix => &[
                b"Invalid prefix \"",
                &recognized,
                b"\", interpreting as \"0",
                suffix,
            ],
            Diagnostic::MissingDigits => &[
                b"Invalid quantity \"",
                &input,
                b"\": no digits after base prefix, interpreting as \"0",
                suffix,
            ],
            Diagnostic::InvalidDigits => &[
                b"Invalid quantity \"",
                &input,
                b"\": no valid leading digits, interpreting as \"0",
                suffix,
            ],
            Diagnostic::UnknownMultiplier => &[
                b"Invalid quantity \"",
                &input,
                b"\": unknown multiplier \"",
                &multiplier,
                b"\", interpreting as \"",
                &recognized,
                suffix,
            ],
            Diagnostic::TrailingBytes => &[
                b"Invalid quantity \"",
                &input,
                b"\", interpreting as \"",
                &recognized,
                &multiplier,
                suffix,
            ],
            Diagnostic::Overflow => &[
                b"Invalid quantity \"",
                &input,
                b"\": value is out of range, using overflow result for backwards compatibility",
            ],
        };
        Ok(Some(ByteString::from_slices(parts, limit, limit)?))
    }
}
