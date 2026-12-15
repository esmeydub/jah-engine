#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey as K, ByteString, DataError, PhpArray, Value};
fn int(v: Option<&Value>) -> i64 { match v { Some(Value::Int(x)) => *x, _ => panic!("expected integer") } }
#[test]
fn string_cow_and_errors() {
    let a=ByteString::from_bytes(&[0,255,65],4).unwrap();
    let mut b=a.share();
    assert!(a.shares_storage(&b));
    assert_eq!(b.append(b"ab"),Err(DataError::LimitExceeded));
    assert_eq!(b.set_byte(3,7),Err(DataError::OutOfBounds));
    assert!(a.shares_storage(&b));
    let mut b=b.try_into_bytes().unwrap_err();
    b.set_byte(2,90).unwrap(); b.append(b"!").unwrap();
    assert_eq!(a.as_bytes(), &[0,255,65]); assert_eq!(b.as_bytes(), &[0,255,90,33]);
    assert!(!a.shares_storage(&b));
    let mut c=a.share(); c.clear(); assert_eq!(a.len(),3); assert!(c.is_empty());
}
#[test]
fn packed_cow_and_promotion() {
    let mut a=PhpArray::new(8);
    for i in 0..4 { assert_eq!(a.append(Value::Int(i)).unwrap(),i); }
    assert!(a.is_packed()); let mut b=a.share();
    assert!(a.shares_storage(&b));
    b.set(K::int(0),Value::Int(99)).unwrap();
    assert!(!a.shares_storage(&b)); assert_eq!(int(a.get(&K::int(0))),0);
    assert_eq!(int(b.get(&K::int(0))),99);
    b.set(K::bytes(b"x"),Value::Int(7)).unwrap(); assert!(!b.is_packed());
    b.remove(&K::int(1)).unwrap(); b.set(K::int(1),Value::Int(8)).unwrap();
    assert_eq!(b.entry(4).unwrap().0,K::int(1));
    assert_eq!(a.len(),4); assert_eq!(b.len(),5);
    assert_eq!(b.append(Value::Int(9)).unwrap(),4);
}
#[test]
fn integer_keys_and_append_boundaries() {
    for (s,k) in [("0",0),("-1",-1),("9223372036854775807",i64::MAX),("-9223372036854775808",i64::MIN)] { assert_eq!(K::bytes(s.as_bytes()).as_int(),Some(k)); }
    for s in ["-0","01","+1","-01","9223372036854775808"," 1",""] { assert_eq!(K::bytes(s.as_bytes()).as_bytes(),Some(s.as_bytes())); }
    let mut a=PhpArray::new(5);
    a.set(K::bytes(b"x"),Value::Null).unwrap();
    a.set(K::int(-4),Value::Int(1)).unwrap(); assert_eq!(a.append(Value::Null).unwrap(),-3);
    a.set(K::int(i64::MAX),Value::Null).unwrap();
    assert!(matches!(a.append(Value::Int(5)),Err((DataError::IndexOccupied,Value::Int(5)))));
    a.remove(&K::int(i64::MAX)).unwrap(); assert_eq!(a.append(Value::Null).unwrap(),i64::MAX);
    let mut b=PhpArray::new(5); b.append(Value::Int(1)).unwrap(); b.remove(&K::int(0)).unwrap();
    assert_eq!(b.append(Value::Null).unwrap(),1); assert!(!b.is_packed());
}
#[test]
fn limits_and_nested_values() {
    let mut child=PhpArray::new(2); child.append(Value::Int(1)).unwrap();
    let mut a=PhpArray::new(1); a.append(Value::Array(child)).unwrap(); let mut b=a.share();
    assert!(matches!(b.append(Value::Int(8)),Err((DataError::LimitExceeded,Value::Int(8)))));
    assert!(matches!(b.set(K::int(0),Value::Undefined),Err((DataError::InvalidValue,Value::Undefined))));
    assert!(a.shares_storage(&b));
    let mut changed=match b.get(&K::int(0)).unwrap() { Value::Array(x)=>x.share(), _=>panic!() };
    changed.set(K::int(0),Value::Int(2)).unwrap(); b.set(K::int(0),Value::Array(changed)).unwrap();
    for (arr,n) in [(&a,1),(&b,2)] { match arr.get(&K::int(0)).unwrap() { Value::Array(x)=>assert_eq!(int(x.get(&K::int(0))),n), _=>panic!() } }
}
#[test]
fn ordered_random_updates() {
    let mut a=PhpArray::new(64); let mut model:Vec<(i64,i64)>=Vec::new(); let mut seed=17u64;
    for step in 0..4096i64 {
        seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1); let k=((seed>>32)%32) as i64-16;
        if seed&3==0 { a.remove(&K::int(k)).unwrap(); model.retain(|(key,_)|*key!=k); }
        else { a.set(K::int(k),Value::Int(step)).unwrap(); if let Some(x)=model.iter_mut().find(|(key,_)|*key==k) { x.1=step; } else { model.push((k,step)); } }
        assert_eq!(a.len(),model.len()); for (i,(k,v)) in model.iter().enumerate() { let (key,value)=a.entry(i).unwrap(); assert_eq!(key,K::int(*k)); assert_eq!(int(Some(value)),*v); }
    }
}
