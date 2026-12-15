#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey as K, ByteString, DataError, Heap, IntegerValues, PhpArray, Value};
fn num(v: Option<&Value>) -> i64 { match v { Some(Value::Int(n)) => *n, _ => panic!("int") } }
#[test]
fn preparation_preserves_values_and_shared_source() {
    let mut a=PhpArray::new(1025);
    for i in 0..1024 { a.append(Value::Int(i)).unwrap(); }
    let old=a.share(); assert!(a.prepare_segmented().unwrap()); assert!(!a.prepare_segmented().unwrap());
    assert!(!a.shares_storage(&old)); let mut b=a.share();
    b.set(K::int(256),Value::Int(-1)).unwrap(); assert_eq!(a.shared_segments(&b),Some(3));
    assert!(b.prepare_contiguous().unwrap()); assert!(!b.prepare_contiguous().unwrap());
    for i in 0..1024 { assert_eq!(num(old.get(&K::int(i))),i); assert_eq!(num(b.get(&K::int(i))),if i==256 {-1}else{i}); }
    assert_eq!(b.append(Value::Null).unwrap(),1024);
    assert!(b.append(Value::Null).is_err());
}
#[test]
fn conversion_preserves_next_key_and_mixed_refusal() {
    let mut a=PhpArray::new(8); a.append(Value::Int(0)).unwrap(); a.append(Value::Int(1)).unwrap();
    a.remove(&K::int(1)).unwrap(); a.prepare_segmented().unwrap(); a.prepare_contiguous().unwrap();
    assert_eq!(a.append(Value::Int(2)).unwrap(),2); assert!(!a.is_packed());
    let b=a.share(); assert!(!a.prepare_segmented().unwrap()); assert!(!a.prepare_contiguous().unwrap()); assert!(a.shares_storage(&b));
    let mut empty=PhpArray::new(0); assert!(empty.prepare_segmented().unwrap()); assert!(empty.append(Value::Null).is_err()); assert!(empty.prepare_contiguous().unwrap());
}
#[test]
fn conversion_retains_binary_and_identity_edges() {
    let mut h=Heap::new(16,4,4096); let o=h.object().unwrap();
    let s=ByteString::from_bytes(b"\0\xff",2).unwrap(); let mut a=PhpArray::new(3);
    a.append(Value::Object(o)).unwrap(); a.append(Value::Bytes(s.share())).unwrap();
    a.prepare_segmented().unwrap(); a.prepare_contiguous().unwrap();
    assert!(matches!(a.get(&K::int(1)),Some(Value::Bytes(x)) if x.shares_storage(&s)));
    let root=h.root(&Value::Array(a)).unwrap(); assert_eq!(h.collect().unwrap().objects,0);
    h.remove_root(root).unwrap(); assert_eq!(h.collect().unwrap().objects,1);
}
#[test]
fn integer_limits_reuse_and_widening() {
    let mut a=IntegerValues::with_capacity(3,3).unwrap();
    for x in [i64::MIN,0,i64::MAX] { a.push(x).unwrap(); }
    assert_eq!(a.push(4),Err(DataError::LimitExceeded)); assert_eq!(a.replace(3,4),Err(DataError::OutOfBounds));
    assert_eq!(a.replace(1,-1).unwrap(),0); assert_eq!(a.pop(),Some(i64::MAX));
    let mut b=a.try_into_general().unwrap(); assert_eq!(num(b.get(0)),i64::MIN); assert_eq!(num(b.get(1)),-1);
    b.push(Value::Bool(true)).unwrap(); assert!(b.push(Value::Null).is_err());
    let mut c=IntegerValues::new(2); c.push(7).unwrap(); let cap=c.capacity(); c.clear(); assert_eq!(c.capacity(),cap); assert!(c.is_empty());
    assert!(IntegerValues::with_capacity(3,2).is_err());
}
