//! Numeric power. Integer products remain exact until the first overflow.
use super::{Error, Number, Value};

pub(super) fn evaluate(base: Number, exponent: Number) -> Result<Value, Error> {
    if let (Number::Int(mut factor), Number::Int(mut remaining)) = (base, exponent) {
        if remaining >= 0 {
            let mut product = 1_i64;
            if remaining == 0 { return Ok(Value::Int(1)); }
            if factor == 0 { return Ok(Value::Int(0)); }
            // Exponentiation by squaring: at most 125 iterations for i64.
            // Preserve the integer intermediates and the floating promotion point.
            while remaining > 0 {
                if remaining % 2 != 0 {
                    remaining -= 1;
                    if let Some(next) = product.checked_mul(factor) {
                        product = next;
                    } else {
                        let promoted = product as f64 * factor as f64;
                        return Ok(Value::Float(promoted * (factor as f64).powf(remaining as f64)));
                    }
                } else {
                    remaining /= 2;
                    if let Some(next) = factor.checked_mul(factor) {
                        factor = next;
                    } else {
                        let promoted = factor as f64 * factor as f64;
                        return Ok(Value::Float(product as f64 * promoted.powf(remaining as f64)));
                    }
                }
            }
            return Ok(Value::Int(product));
        }
    }
    let (base, exponent) = (base.float(), exponent.float());
    // PHP 8.4 deprecates zero raised to a negative power. Until diagnostics
    // are implemented, explicitly refuse this domain rather than hide the warning.
    if base == 0.0 && exponent < 0.0 { return Err(Error::DeprecatedZeroPower); }
    Ok(Value::Float(base.powf(exponent)))
}
