//! Decode source numbers. Overflowed integers use the nearest PHP float.
use crate::Value;

pub(crate) fn read(raw: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(raw).ok()?;
    if let Some(radix) = super::explicit_radix(raw) {
        return power_of_two_integer(&raw[2..], radix);
    }
    if raw.iter().any(|&byte| matches!(byte, b'.' | b'e' | b'E')) {
        return text.parse().ok().map(Value::Float);
    }
    if raw.len() > 1 && raw[0] == b'0' {
        return power_of_two_integer(raw, 8);
    }
    if let Ok(value) = text.parse::<i64>() {
        return Some(Value::Int(value));
    }
    text.parse().ok().map(Value::Float)
}

fn power_of_two_integer(raw: &[u8], radix: u32) -> Option<Value> {
    if raw.is_empty() {
        return None;
    }
    let text = std::str::from_utf8(raw).ok()?;
    if let Ok(value) = i64::from_str_radix(text, radix) {
        return Some(Value::Int(value));
    }

    let width = radix.ilog2();
    let mut significant = 0u64;
    let mut count = 0usize;
    let mut sticky = false;
    for digit in text.chars().map(|ch| ch.to_digit(radix)) {
        let digit = digit?;
        for bit in (0..width).rev().map(|shift| (digit >> shift) & 1) {
            if count == 0 && bit == 0 {
                continue;
            }
            if count < 54 {
                significant = (significant << 1) | u64::from(bit);
            } else {
                sticky |= bit == 1;
            }
            count += 1;
        }
    }
    if count > 1024 {
        return Some(Value::Float(f64::INFINITY));
    }
    let guard = significant & 1 != 0;
    let leading = significant >> 1;
    let rounded = leading + u64::from(guard && (sticky || leading & 1 == 1));
    Some(Value::Float((rounded as f64) * 2f64.powi(i32::try_from(count.checked_sub(53)?).ok()?)))
}
