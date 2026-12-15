#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey as K, ByteString, DataError, Heap, PhpArray, Value};
fn num(v: Option<&Value>) -> i64 { match v { Some(Value::Int(n)) => *n, _ => panic!("integer expected") } }
fn filled(n: usize, limit: usize) -> PhpArray {
    let mut a=PhpArray::new_segmented(limit);
    for i in 0..n { a.append(Value::Int(i as i64)).unwrap(); }
    a
}
#[test]
fn separates_only_touched_blocks() {
    let a=filled(1024,1024); let mut b=a.share();
    assert_eq!(a.shared_segments(&b),Some(4));
    for i in [0,255,256,1023] { b.set(K::int(i),Value::Int(-1)).unwrap(); }
    assert_eq!(a.shared_segments(&b),Some(1));
    for i in 0..1024 { assert_eq!(num(a.get(&K::int(i))),i); assert_eq!(num(b.get(&K::int(i))),if [0,255,256,1023].contains(&i){-1}else{i}); }
    let c=b.share(); b.set(K::int(300),Value::Int(-2)).unwrap(); assert_eq!(num(c.get(&K::int(300))),300);
}
#[test]
fn append_remove_and_promotion_preserve_order() {
    let a=filled(256,260); let mut b=a.share(); b.append(Value::Int(256)).unwrap();
    assert_eq!(b.segment_count(),Some(2)); assert_eq!(a.shared_segments(&b),Some(1));
    assert_eq!(num(b.remove(&K::int(256)).unwrap().as_ref()),256);
    assert_eq!(b.segment_count(),Some(1));
    assert_eq!(b.append(Value::Int(257)).unwrap(),257); assert!(!b.is_packed());
    b.remove(&K::int(10)).unwrap(); b.set(K::int(10),Value::Int(999)).unwrap();
    assert_eq!(b.entry(256).unwrap().0,K::int(10)); assert_eq!(num(a.get(&K::int(10))),10);
    let mut c=a.share(); c.set(K::bytes(b"x"),Value::Null).unwrap(); assert_eq!(c.entry(256).unwrap().0,K::bytes(b"x"));
}
#[test]
fn rejected_writes_do_not_detach_and_keep_ownership() {
    let a=filled(257,257); let mut b=a.share();
    let bytes=ByteString::from_bytes(b"\0\xff",2).unwrap();
    let err=b.append(Value::Bytes(bytes.share())).unwrap_err();
    assert!(matches!(err,(DataError::LimitExceeded,Value::Bytes(ref x)) if x.shares_storage(&bytes)));
    assert!(matches!(b.set(K::int(1),Value::Undefined),Err((DataError::InvalidValue,Value::Undefined))));
    assert!(a.shares_storage(&b)); assert_eq!(a.shared_segments(&b),Some(2));
    let mut empty=PhpArray::new_segmented(0); assert!(empty.append(Value::Null).is_err());
}
#[test]
fn segmented_edges_are_visible_to_collector() {
    let mut h=Heap::new(16,4,4096); let o=h.object().unwrap();
    let mut a=filled(256,258); a.append(Value::Object(o)).unwrap(); let mut b=a.share();
    b.set(K::int(0),Value::Null).unwrap();
    let root=h.root(&Value::Array(b)).unwrap(); assert_eq!(h.collect().unwrap().objects,0);
    h.remove_root(root).unwrap(); assert_eq!(h.collect().unwrap().objects,1);
    assert!(h.root(&Value::Array(a)).is_err());
}
#[test]
fn randomized_versions_match_contiguous() {
    let mut a=PhpArray::new(1024); let mut b=PhpArray::new_segmented(1024);
    for i in 0..768 { a.append(Value::Int(i)).unwrap(); b.append(Value::Int(i)).unwrap(); }
    let mut seed=93u64;
    for step in 0..2048 { seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1); let i=((seed>>32)%768) as i64;
        let old_a=a.share(); let old_b=b.share();
        a.set(K::int(i),Value::Int(step)).unwrap(); b.set(K::int(i),Value::Int(step)).unwrap();
        assert_eq!(num(old_a.get(&K::int(i))),num(old_b.get(&K::int(i))));
        for j in [0,i,255,256,511,512,767] { assert_eq!(num(a.get(&K::int(j))),num(b.get(&K::int(j)))); }
    }
    for i in 0..768 { assert_eq!(num(a.get(&K::int(i))),num(b.get(&K::int(i)))); }
}
