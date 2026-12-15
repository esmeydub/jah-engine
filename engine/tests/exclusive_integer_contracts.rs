#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey as K, DataError, Heap, PhpArray, Value};

#[test]
fn exclusive_integer_replacement_keeps_limits_and_next_key() {
    let mut a=PhpArray::new(2);
    a.append(Value::Int(1)).unwrap();
    a.append(Value::Int(2)).unwrap();
    assert!(matches!(a.set(K::int(0),Value::Int(9)).unwrap(),Some(Value::Int(1))));
    assert!(matches!(a.get(&K::int(0)),Some(Value::Int(9))));
    assert_eq!(a.set(K::int(2),Value::Int(3)).unwrap_err().0,DataError::LimitExceeded);
    assert_eq!(a.set(K::int(0),Value::Undefined).unwrap_err().0,DataError::InvalidValue);
    a.remove(&K::int(1)).unwrap();
    assert_eq!(a.append(Value::Int(4)).unwrap(),2);
    assert!(!a.has_identity_edges());
}
#[test]
fn shared_packed_falls_back_to_cow() {
    let mut a=PhpArray::new(4);
    a.append(Value::Int(7)).unwrap();
    let b=a.share();
    assert!(matches!(a.set(K::int(0),Value::Int(8)).unwrap(),Some(Value::Int(7))));
    assert!(!a.shares_storage(&b));
    assert!(matches!(b.get(&K::int(0)),Some(Value::Int(7))));
    assert!(matches!(a.get(&K::int(0)),Some(Value::Int(8))));
}
#[test]
fn integer_fast_path_preserves_other_identity_edges() {
    let mut h=Heap::new(16,4,128);
    let o=h.object().unwrap();
    let mut child=PhpArray::new(4);
    child.append(Value::Object(o)).unwrap();
    let mut a=PhpArray::new(4);
    a.append(Value::Int(1)).unwrap();
    a.append(Value::Array(child)).unwrap();
    a.set(K::int(0),Value::Int(2)).unwrap();
    assert!(a.has_identity_edges());
    let root=h.root(&Value::Array(a.share())).unwrap();
    h.collect().unwrap();
    assert!(h.is_live(o));
    a.set(K::int(1),Value::Int(3)).unwrap();
    assert!(!a.has_identity_edges());
    h.remove_root(root).unwrap();
    h.collect().unwrap();
    assert!(!h.is_live(o));
}
#[test]
fn other_representations_and_value_changes_keep_general_contract() {
    let mut a=PhpArray::new_segmented(4);
    a.append(Value::Int(1)).unwrap();
    let b=a.share();
    a.set(K::int(0),Value::Int(2)).unwrap();
    assert!(matches!(b.get(&K::int(0)),Some(Value::Int(1))));
    a.set(K::bytes(b"x"),Value::Int(3)).unwrap();
    assert!(!a.is_packed());
    a.set(K::int(0),Value::Int(4)).unwrap();
    assert!(matches!(a.get(&K::int(0)),Some(Value::Int(4))));
    let mut c=PhpArray::new(4);
    c.append(Value::Int(5)).unwrap();
    c.set(K::int(0),Value::Null).unwrap();
    assert!(matches!(c.set(K::int(0),Value::Int(6)).unwrap(),Some(Value::Null)));
}
