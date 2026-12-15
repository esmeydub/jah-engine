//! Bounded ordered strict comparison, independent of the physical array representation.
//! VM arrays cannot contain reference cells yet. Object values are opaque identities.
use super::{binary, compound_value, Error, Op, Value};
use crate::array::MAX_ARRAY_DEPTH;

pub(super) const TOTAL_WORK: usize = 64 * 1024 * 1024;
const PER_COMPARISON: usize = 4 * 1024 * 1024;

#[inline]
pub(super) fn applies(op: Op, a: &Value, b: &Value) -> bool {
    matches!(op, Op::StrictEq | Op::StrictNe) &&
        (matches!(a,Value::Array(_)) || matches!(b,Value::Array(_)))
}
fn charge(remaining: &mut usize, amount: usize) -> Result<(),Error> {
    *remaining=remaining.checked_sub(amount).ok_or(Error::ResourceLimit)?;
    Ok(())
}
fn equal(a: &Value,b: &Value,depth: usize,remaining: &mut usize) -> Result<bool,Error> {
    charge(remaining,1)?;
    if !compound_value(a) || !compound_value(b) { return Err(Error::UnsupportedValue); }
    match (a,b) {
        (Value::Array(x),Value::Array(y)) => {
            if depth >= MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            // PHP identity of the same backing table, including non-reflexive floats.
            if x.shares_storage(y) { return Ok(true); }
            if x.len()!=y.len() { return Ok(false); }
            for i in 0..x.len() {
                charge(remaining,1)?;
                let (kx,vx)=x.entry(i).ok_or(Error::InvalidProgram)?;
                let (ky,vy)=y.entry(i).ok_or(Error::InvalidProgram)?;
                // Conservative byte-work budget: account for the longer binary key.
                charge(remaining,kx.as_bytes().map_or(0,|b|b.len()).max(ky.as_bytes().map_or(0,|b|b.len())))?;
                if kx!=ky || !equal(vx,vy,depth+1,remaining)? { return Ok(false); }
            }
            Ok(true)
        },
        (Value::Array(_),_) | (_,Value::Array(_)) => Ok(false),
        _ => {
            if let (Value::Bytes(x),Value::Bytes(y))=(a,b) {
                charge(remaining,x.len().max(y.len()))?;
            }
            match binary(Op::StrictEq,a,b,0)? {
                Value::Bool(v)=>Ok(v),
                _=>Err(Error::InvalidProgram),
            }
        },
    }
}
#[inline(never)]
pub(super) fn compare(op: Op,a: &Value,b: &Value,total: &mut usize) -> Result<Value,Error> {
    let budget=(*total).min(PER_COMPARISON);
    let mut remaining=budget;
    let result=equal(a,b,0,&mut remaining);
    *total-=budget-remaining;
    let same=result?;
    Ok(Value::Bool(if op==Op::StrictEq {same} else {!same}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PhpArray,ByteString};
    fn pair()->(Value,Value){
        let mut a=PhpArray::new(2);let mut b=PhpArray::new_segmented(2);
        a.append(Value::Int(1)).unwrap();b.append(Value::Int(1)).unwrap();
        (Value::Array(a),Value::Array(b))
    }
    #[test] fn cumulative_budget(){
        let(a,b)=pair();let mut total=6;
        assert!(matches!(compare(Op::StrictEq,&a,&b,&mut total).unwrap(),Value::Bool(true)));
        assert_eq!(total,3);
        assert!(matches!(compare(Op::StrictEq,&a,&b,&mut total).unwrap(),Value::Bool(true)));
        assert_eq!(total,0);
        assert_eq!(compare(Op::StrictEq,&a,&b,&mut total).unwrap_err(),Error::ResourceLimit);
    }
    #[test] fn byte_work_budget(){
        let mut a=PhpArray::new(8);let mut b=PhpArray::new_segmented(8);
        let s=ByteString::from_bytes(&vec![b'x';1024*1024],1024*1024).unwrap();
        for _ in 0..5 {a.append(Value::Bytes(s.share())).unwrap();b.append(Value::Bytes(s.share())).unwrap();}
        let mut total=TOTAL_WORK;
        assert_eq!(compare(Op::StrictEq,&Value::Array(a),&Value::Array(b),&mut total).unwrap_err(),Error::ResourceLimit);
    }
    #[test] fn shared_nan(){
        let mut a=PhpArray::new(2);a.append(Value::Float(f64::NAN)).unwrap();
        let b=a.share();let mut c=PhpArray::new(2);c.append(Value::Float(f64::NAN)).unwrap();
        let mut total=TOTAL_WORK;let a=Value::Array(a);
        assert!(matches!(compare(Op::StrictEq,&a,&Value::Array(b),&mut total).unwrap(),Value::Bool(true)));
        assert!(matches!(compare(Op::StrictEq,&a,&Value::Array(c),&mut total).unwrap(),Value::Bool(false)));
    }
    #[test] fn exponential_dag_is_bounded(){
        let(mut a,mut b)=pair();
        for _ in 0..22 {
            let mut x=PhpArray::new(2);let mut y=PhpArray::new_segmented(2);
            x.append(a.share()).unwrap();x.append(a).unwrap();
            y.append(b.share()).unwrap();y.append(b).unwrap();
            a=Value::Array(x);b=Value::Array(y);
        }
        let mut total=TOTAL_WORK;
        assert_eq!(compare(Op::StrictEq,&a,&b,&mut total).unwrap_err(),Error::ResourceLimit);
    }
}
