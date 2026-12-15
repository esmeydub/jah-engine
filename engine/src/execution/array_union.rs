//! Left-biased ordered PHP array union; bounded logical work per execution.
use super::{Error, Op, Value};
use crate::ArrayKey;

pub(super) const TOTAL_WORK: usize = 64 * 1024 * 1024;

#[inline]
pub(super) fn applies(op: Op, a: &Value, b: &Value) -> bool {
    op == Op::Add && matches!((a,b), (Value::Array(_),Value::Array(_)))
}
fn charge(remaining: &mut usize, amount: usize) -> Result<(),Error> {
    *remaining=remaining.checked_sub(amount).ok_or(Error::ResourceLimit)?;
    Ok(())
}
fn charge_key(remaining: &mut usize, key: &ArrayKey) -> Result<(),Error> {
    // One logical visit and the key length, not a count of physical hash passes.
    charge(remaining,1)?;
    charge(remaining,key.as_bytes().map_or(0,|b|b.len()))
}
#[inline(never)]
pub(super) fn union(a: &Value,b: &Value,in_place: bool,remaining: &mut usize) -> Result<Value,Error> {
    let (Value::Array(left),Value::Array(right))=(a,b) else {return Err(Error::UnsupportedOperands);};
    charge(remaining,1)?;
    // Zend preserves table identity for the in-place self-union. Ordinary +
    // produces a distinct table even if every key overlaps (NaN is observable).
    if in_place && left.shares_storage(right) {return Ok(Value::Array(left.share()));}
    // An empty table with deleted keys can have representation-dependent append
    // history in Zend. Do not silently choose a wrong cursor for ordinary +.
    if !in_place && left.is_empty() && left.has_append_history() && !right.is_empty() {
        return Err(Error::UnsupportedOperands);
    }
    for j in 0..left.len() {
        let (key,_)=left.entry(j).ok_or(Error::InvalidProgram)?;
        charge_key(remaining,&key)?;
    }
    let mut result=left.duplicate_table()?;
    if !left.shares_storage(right) {
        for i in 0..right.len() {
            let (key,value)=right.entry(i).ok_or(Error::InvalidProgram)?;
            charge_key(remaining,&key)?;
            if left.get(&key).is_some() {continue;}
            result.set(key,value.share()).map_err(|(e,_)|Error::Data(e))?;
        }
    }
    Ok(Value::Array(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PhpArray;
    fn packed(v:i64)->Value {let mut a=PhpArray::new(8);a.append(Value::Int(v)).unwrap();Value::Array(a)}
    #[test] fn budget_exact(){let a=packed(1);let b=packed(2);let mut budget=3;assert!(union(&a,&b,false,&mut budget).is_ok());assert_eq!(budget,0);assert_eq!(union(&a,&b,false,&mut budget).unwrap_err(),Error::ResourceLimit);}
    #[test] fn identity(){let a=packed(1);let Value::Array(left)=&a else{panic!()};let mut budget=8;let Value::Array(c)=union(&a,&a,false,&mut budget).unwrap() else{panic!()};assert!(!c.shares_storage(left));let Value::Array(d)=union(&a,&a,true,&mut budget).unwrap() else{panic!()};assert!(d.shares_storage(left));}
}
