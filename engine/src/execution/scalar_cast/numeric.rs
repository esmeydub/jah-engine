//! Explicit numeric casts only. Never use for implicit arithmetic or array keys.
use super::Error;

fn whitespace(b: u8) -> bool { matches!(b,b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) }
fn digits(s: &[u8], mut i: usize) -> usize {
    while s.get(i).is_some_and(u8::is_ascii_digit) { i += 1; }
    i
}
// No allocation; incomplete exponents are not part of the decimal prefix.
fn prefix(raw: &[u8]) -> Result<Option<&str>, Error> {
    let Some(start) = raw.iter().position(|b| !whitespace(*b)) else { return Ok(None); };
    let s = &raw[start..];
    let begin = if matches!(s.first(),Some(b'+' | b'-')) { 1 } else { 0 };
    let end_integer = digits(s, begin);
    let mut i = end_integer;
    if s.get(i) == Some(&b'.') {
        i += 1;
        let fraction = i;
        i = digits(s,i);
        if end_integer == begin && i == fraction { return Ok(None); }
    } else if end_integer == begin { return Ok(None); }
    if matches!(s.get(i),Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(s.get(j),Some(b'+' | b'-')) { j += 1; }
        let exponent = j;
        j = digits(s,j);
        if j != exponent { i = j; }
    }
    // Only ASCII bytes consumed by the grammar above.
    Ok(Some(std::str::from_utf8(&s[..i]).map_err(|_| Error::UnsupportedOperands)?))
}
fn float_text(s: &str) -> Result<f64,Error> {
    s.parse::<f64>().map_err(|_| Error::UnsupportedOperands)
}
pub(super) fn string_float(raw: &[u8]) -> Result<f64,Error> {
    match prefix(raw)? { Some(s) => float_text(s), None => Ok(0.0) }
}
pub(super) fn string_integer(raw: &[u8]) -> Result<i64,Error> {
    let Some(s) = prefix(raw)? else { return Ok(0); };
    // Preserve exact integers above 2^53 before any float conversion.
    if let Ok(n) = s.parse::<i64>() { return Ok(n); }
    let x = float_text(s)?;
    // PHP clamps finite overflowing numeric strings, but not native doubles.
    Ok(if x.is_finite() { x.trunc() as i64 } else { 0 })
}
pub(super) fn native_integer(x: f64) -> i64 {
    if !x.is_finite() { return 0; }
    if (-9223372036854775808.0..9223372036854775808.0).contains(&x) {
        return x.trunc() as i64;
    }
    // IEEE binary64 remainder with 2^64: magnitude is strictly below 2^64.
    // A negative remainder stays negative. Convert magnitude, then apply sign
    // in unsigned space and reinterpret using Rust's defined integer cast.
    let r = x.abs() % 18446744073709551616.0;
    let n = r as u64;
    (if x.is_sign_negative() { n.wrapping_neg() } else { n }) as i64
}
