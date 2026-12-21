//! Integer-context conversion for the diagnostic-free, in-range subset.
//! Float fractions, non-finite and out-of-range values remain explicit errors.
use super::{arithmetic_coercion, diagnostics::Context, Error, Number, Op, Value};

pub(super) fn exact_float(x: f64) -> Result<i64, Error> {
    // i64::MAX as f64 rounds to 2^63. The upper bound must be exclusive.
    if !(-9223372036854775808.0..9223372036854775808.0).contains(&x) || x.trunc() != x {
        return Err(Error::UnsupportedOperands);
    }
    Ok(x as i64)
}

#[inline(never)]
pub(super) fn integer(v: &Value, limit: usize) -> Result<i64, Error> {
    match arithmetic_coercion::number(v,limit)? {
        Number::Int(x) => Ok(x),
        Number::Float(x) => exact_float(x),
    }
}

/// Apply PHP integer-operator conversion, keeping the operand for its diagnostic.
pub(super) fn operator_operand(
    original: &Value, converted: Value, context: Context<'_>,
    output: &mut Vec<u8>, output_limit: usize,
) -> Result<Value, Error> {
    let Value::Float(number) = converted else { return Ok(converted); };
    if let Ok(integer) = exact_float(number) {
        return Ok(Value::Int(integer));
    }
    context.integer_precision_loss(original, number, output, output_limit)?;
    const HALF: f64 = 9_223_372_036_854_775_808.0;
    const RANGE: f64 = 2.0 * HALF;
    let remainder = if number.is_finite() { number.trunc() % RANGE } else { 0.0 };
    let signed = if remainder >= HALF { remainder - RANGE }
        else if remainder < -HALF { remainder + RANGE }
        else { remainder };
    Ok(Value::Int(signed as i64))
}

pub(super) fn binary_operator(op: Op) -> bool {
    matches!(op, Op::Mod | Op::BitAnd | Op::BitOr | Op::BitXor | Op::ShiftLeft | Op::ShiftRight)
}

/// Weak integer parameter conversion for calls without pending PHP deprecations.
pub(super) fn parameter(v: &Value, limit: usize) -> Result<i64, Error> {
    if matches!(v, Value::Null) {
        return Err(Error::UnsupportedOperands);
    }
    integer(v, limit)
}

// Native doubles wrap on overflow. The caller selects the diagnostic policy.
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
