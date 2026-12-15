//! PHP 8.4 scalar comparisons involving binary strings, including the
//! locale-independent default-precision float-to-text fallback.
use super::{float_text::FloatText, numeric_string::{classify, NumericString}, truth, Error, Op, Value};
use std::cmp::Ordering;

fn pair(a: &[u8], b: &[u8]) -> Ordering {
    use NumericString::{Int, Float};
    if a == b { return Ordering::Equal; }
    match (classify(a), classify(b)) {
        (Some(Int(x)), Some(Int(y))) => x.cmp(&y),
        (Some(Int(_)), Some(Float { overflow: 1, .. })) => Ordering::Less,
        (Some(Int(_)), Some(Float { overflow: -1, .. })) => Ordering::Greater,
        (Some(Float { overflow: 1, .. }), Some(Int(_))) => Ordering::Greater,
        (Some(Float { overflow: -1, .. }), Some(Int(_))) => Ordering::Less,
        (Some(Float { value: x, overflow: ox }), Some(Float { value: y, overflow: oy }))
            if x == y && (!x.is_finite() || (ox != 0 && ox == oy)) => a.cmp(b),
        (Some(x), Some(y)) => x.float().partial_cmp(&y.float()).unwrap_or(Ordering::Greater),
        _ => a.cmp(b),
    }
}
fn integer_text_order(n: i64, b: &[u8]) -> Ordering {
    // At most 19 decimal digits and a sign, including i64::MIN.
    let mut buf = [0u8; 20];
    let mut at = buf.len();
    let mut magnitude = n.unsigned_abs();
    loop {
        at -= 1;
        buf[at] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 { break; }
    }
    if n < 0 { at -= 1; buf[at] = b'-'; }
    buf[at..].cmp(b)
}
fn integer(n: i64, b: &[u8]) -> Option<Ordering> {
    match classify(b) {
        Some(NumericString::Int(x)) => Some(n.cmp(&x)),
        Some(x) => (n as f64).partial_cmp(&x.float()),
        None => Some(integer_text_order(n, b)),
    }
}
fn float(n: f64, b: &[u8]) -> Result<Option<Ordering>, Error> {
    if n.is_nan() { return Ok(None); }
    match classify(b) {
        Some(x) => Ok(n.partial_cmp(&x.float())),
        None => Ok(Some(FloatText::new(n)?.bytes().cmp(b))),
    }
}
#[inline(never)]
pub(super) fn compare(op: Op, a: &Value, b: &Value, limit: usize) -> Result<Value, Error> {
    for v in [a,b] {
        if let Value::Bytes(x) = v { if x.len() > limit { return Err(Error::ResourceLimit); } }
    }
    let order = match (a,b) {
        (Value::Bytes(x), Value::Bytes(y)) => Some(if x.shares_storage(y) { Ordering::Equal } else { pair(x.as_bytes(), y.as_bytes()) }),
        (Value::Bytes(x), Value::Null) => Some(x.len().cmp(&0)),
        (Value::Null, Value::Bytes(x)) => Some(0usize.cmp(&x.len())),
        (Value::Bool(_), Value::Bytes(_)) | (Value::Bytes(_), Value::Bool(_)) => Some(truth(a)?.cmp(&truth(b)?)),
        (Value::Int(x), Value::Bytes(y)) => integer(*x,y.as_bytes()),
        (Value::Bytes(x), Value::Int(y)) => integer(*y,x.as_bytes()).map(Ordering::reverse),
        (Value::Float(x), Value::Bytes(y)) => float(*x,y.as_bytes())?,
        (Value::Bytes(x), Value::Float(y)) => float(*y,x.as_bytes())?.map(Ordering::reverse),
        _ => return Err(Error::UnsupportedOperands),
    };
    let equal = order == Some(Ordering::Equal);
    let less = order == Some(Ordering::Less);
    let greater = order == Some(Ordering::Greater);
    Ok(match op {
        Op::LooseEq => Value::Bool(equal), Op::LooseNe => Value::Bool(!equal),
        Op::Less => Value::Bool(less), Op::LessEq => Value::Bool(less || equal),
        Op::Greater => Value::Bool(greater), Op::GreaterEq => Value::Bool(greater || equal),
        Op::Spaceship => Value::Int(if equal {0} else if less {-1} else {1}),
        _ => return Err(Error::UnsupportedOperands),
    })
}
