//! Directional PHP array comparisons. A missing key returns +1, not a total order.
//! VM comparisons may borrow the identity heap for bounded stdClass comparison.
//! The standalone binary API has no heap and cannot inspect object properties.
use super::{binary, scalar, truth, Error, Op, Value, Heap};
use crate::array::MAX_ARRAY_DEPTH;
use std::cmp::Ordering;

const PER_COMPARISON: usize = 4 * 1024 * 1024;
#[inline]
pub(super) fn applies(op: Op, a: &Value, b: &Value) -> bool {
    matches!(op, Op::LooseEq | Op::LooseNe | Op::Spaceship | Op::Less | Op::LessEq | Op::Greater | Op::GreaterEq)
        && (matches!(a, Value::Array(_)) || matches!(b, Value::Array(_)))
}
#[inline]
pub(super) fn applies_with_heap(op: Op, a: &Value, b: &Value) -> bool {
    applies(op,a,b) || (matches!(op, Op::LooseEq | Op::LooseNe | Op::Spaceship | Op::Less | Op::LessEq | Op::Greater | Op::GreaterEq)
        && (matches!(a, Value::Object(_)) || matches!(b, Value::Object(_))))
}
/// Enum cases compare by identity. Null retains its ordinary ordering against objects.
pub(super) fn enum_comparison(
    op: Op, left: &Value, right: &Value, enum_mask: u64, heap: &Heap,
) -> Result<Option<Value>, Error> {
    if enum_mask == 0 || matches!(left, Value::Null) || matches!(right, Value::Null) {
        return Ok(None);
    }
    let is_enum = |value: &Value| -> Result<bool, Error> {
        let Value::Object(object) = value else { return Ok(false); };
        let tag = heap.object_class(*object)?;
        Ok(tag > 0 && tag <= 64 && enum_mask & (1 << (tag - 1)) != 0)
    };
    if !is_enum(left)? && !is_enum(right)? {
        return Ok(None);
    }
    let equal = matches!((left, right), (Value::Object(a), Value::Object(b)) if a == b);
    Ok(Some(match op {
        Op::LooseEq | Op::LessEq | Op::GreaterEq => Value::Bool(equal),
        Op::LooseNe => Value::Bool(!equal),
        Op::Spaceship => Value::Int(i64::from(!equal)),
        _ => Value::Bool(false),
    }))
}

fn charge(remaining: &mut usize, n: usize) -> Result<(), Error> {
    *remaining = remaining.checked_sub(n).ok_or(Error::ResourceLimit)?;
    Ok(())
}
fn sign(order: Ordering) -> i64 {
    match order { Ordering::Less => -1, Ordering::Equal => 0, Ordering::Greater => 1 }
}
fn order(a: &Value, b: &Value, depth: usize, remaining: &mut usize, string_limit: usize, heap: Option<&Heap>) -> Result<i64, Error> {
    charge(remaining, 1)?;
    match (a,b) {
        (Value::Object(x), Value::Object(y)) => {
            let heap = heap.ok_or(Error::UnsupportedValue)?;
            let (left_class,lhs) = heap.comparison_fields(*x)?;
            let (right_class,rhs) = heap.comparison_fields(*y)?;
            // Object identity, including cycles and non-reflexive floating values.
            if x == y { return Ok(0); }
            if left_class!=right_class {return Ok(1);}
            if super::exceptions::ThrowableClass::is_exception_tag(left_class) { return Err(Error::UnsupportedValue); }
            // The bound also terminates comparisons of distinct recursive graphs.
            if depth >= MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            if lhs.len() != rhs.len() { return Ok(sign(lhs.len().cmp(&rhs.len()))); }
            for (index, (key, value)) in lhs.iter().enumerate() {
                charge(remaining, 1)?;
                // Declared fields retain their position on clone and unset.
                // The same spelling can denote multiple private slots. Extra
                // dynamic properties may instead have a different order.
                let mut found = None;
                if left_class != 0 {
                    let (right_key, right_value) = &rhs[index];
                    charge(remaining, 1 + key.len().max(right_key.len()))?;
                    if key.as_bytes() == right_key.as_bytes() {
                        found = Some(right_value);
                    }
                }
                if found.is_none() {
                    for (other_key, other_value) in rhs {
                        charge(remaining, 1 + key.len().max(other_key.len()))?;
                        if key.as_bytes() == other_key.as_bytes() {
                            found = Some(other_value);
                            break;
                        }
                    }
                }
                let Some(other) = found else { return Ok(1); };
                let value=heap.dereference(value)?;
                let other=heap.dereference(other)?;
                if matches!(value,Value::Undefined) || matches!(other,Value::Undefined) {
                    if matches!((value,other),(Value::Undefined,Value::Undefined)) { continue; }
                    return Ok(1);
                }
                let result = order(value,other,depth+1, remaining, string_limit, Some(heap))?;
                if result != 0 { return Ok(result); }
            }
            Ok(0)
        },
        (Value::Object(id), v) | (v, Value::Object(id)) => {
            let heap = heap.ok_or(Error::UnsupportedValue)?;
            let _ = heap.comparison_fields(*id)?;
            match v {
                Value::Bool(_) | Value::Null => Ok(sign(truth(a)?.cmp(&truth(b)?))),
                Value::Array(_) | Value::Bytes(_) => Ok(if matches!(a,Value::Object(_)) {1} else {-1}),
                // PHP emits a diagnostic for numeric conversion of stdClass.
                _ => Err(Error::UnsupportedValue),
            }
        },
        (Value::Array(x), Value::Array(y)) => {
            if depth >= MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            // Zend's same-table fast path is observable even for non-reflexive NaN.
            if x.shares_storage(y) { return Ok(0); }
            if x.len() != y.len() { return Ok(sign(x.len().cmp(&y.len()))); }
            for i in 0..x.len() {
                charge(remaining, 1)?;
                let (key, lhs) = x.entry(i).ok_or(Error::InvalidProgram)?;
                // Logical budget for the key lookup; not a bound on physical hash probes.
                charge(remaining, key.as_bytes().map_or(0, |bytes| bytes.len()))?;
                let Some(rhs) = y.get(&key) else { return Ok(1); };
                let result = order(lhs, rhs, depth+1, remaining, string_limit, heap)?;
                if result != 0 { return Ok(result); }
            }
            Ok(0)
        },
        (Value::Array(_), v) | (v, Value::Array(_)) if scalar(v) => {
            if matches!(v, Value::Bool(_) | Value::Null) {
                Ok(sign(truth(a)?.cmp(&truth(b)?)))
            } else if matches!(a, Value::Array(_)) { Ok(1) } else { Ok(-1) }
        },
        _ if scalar(a) && scalar(b) => {
            for v in [a,b] {
                if let Value::Bytes(s) = v { charge(remaining, s.len())?; }
            }
            match binary(Op::Spaceship, a, b, string_limit)? {
                Value::Int(n) => Ok(n), _ => Err(Error::InvalidProgram),
            }
        },
        _ => Err(Error::UnsupportedValue),
    }
}
#[inline(never)]
pub(super) fn compare(op: Op, a: &Value, b: &Value, total: &mut usize, string_limit: usize) -> Result<Value, Error> {
    compare_impl(op,a,b,total,string_limit,None)
}
#[inline(never)]
pub(super) fn compare_with_heap(op: Op, a: &Value, b: &Value, total: &mut usize, string_limit: usize, heap: &Heap) -> Result<Value, Error> {
    compare_impl(op,a,b,total,string_limit,Some(heap))
}
fn compare_impl(op: Op, a: &Value, b: &Value, total: &mut usize, string_limit: usize, heap: Option<&Heap>) -> Result<Value, Error> {
    let budget = (*total).min(PER_COMPARISON);
    let mut remaining = budget;
    // PHP > and >= use reversed comparison, not negation of a < b.
    let (left,right) = if matches!(op, Op::Greater | Op::GreaterEq) { (b,a) } else { (a,b) };
    let result = order(left,right,0,&mut remaining,string_limit,heap);
    *total -= budget - remaining;
    let n = result?;
    Ok(match op {
        Op::LooseEq => Value::Bool(n == 0), Op::LooseNe => Value::Bool(n != 0),
        Op::Less | Op::Greater => Value::Bool(n < 0),
        Op::LessEq | Op::GreaterEq => Value::Bool(n <= 0),
        Op::Spaceship => Value::Int(n), _ => return Err(Error::UnsupportedOperands),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::PhpArray;
    #[test] fn exact_budget_and_shared_fast_path() {
        let mut x=PhpArray::new(4); x.append(Value::Int(1)).unwrap();
        let mut y=PhpArray::new_segmented(4); y.append(Value::Int(1)).unwrap();
        let (a,b)=(Value::Array(x),Value::Array(y)); let mut total=3;
        assert!(matches!(compare(Op::LooseEq,&a,&b,&mut total,1024).unwrap(),Value::Bool(true)));
        assert_eq!(total,0);
        assert_eq!(compare(Op::LooseEq,&a,&b,&mut total,1024).unwrap_err(),Error::ResourceLimit);
        let mut total=1;
        assert!(matches!(compare(Op::LooseEq,&a,&a,&mut total,1024).unwrap(),Value::Bool(true)));
        assert_eq!(total,0);
    }
}
