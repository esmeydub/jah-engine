use super::*;
#[test]
fn class_lookup_exact_and_failure_preserves_field() {
    let mut h = Heap::new(8, 4, 64);
    let name = ByteString::from_bytes(b"x", 8).unwrap();
    let id = h.class_object(1, &[(name.share(), Value::Int(3))]).unwrap();
    h.class_work.set(129);
    assert_eq!(
        h.set_property(id, &name, &Value::Int(8)),
        Err(HeapError::WorkLimit)
    );
    assert_eq!(h.class_work.get(), 129);
    assert!(matches!(
        &h.comparison_fields(id).unwrap().1[0].1,
        Value::Int(3)
    ));
    h.class_work.set(130);
    h.set_property(id, &name, &Value::Int(8)).unwrap();
    assert_eq!(h.class_work.get(), 0);
    assert!(matches!(
        &h.comparison_fields(id).unwrap().1[0].1,
        Value::Int(8)
    ));
}
#[test]
fn class_work_checked_and_not_saturated() {
    let h = Heap::new(4, 4, 64);
    assert_eq!(h.class_work.get(), crate::execution::CLASS_WORK);
    h.charge_class_work(crate::execution::CLASS_WORK - 1)
        .unwrap();
    assert_eq!(h.charge_class_work(2), Err(HeapError::WorkLimit));
    assert_eq!(h.class_work.get(), 1);
    h.charge_class_work(1).unwrap();
    assert_eq!(h.class_work.get(), 0);
}
#[test]
fn class_tag_and_edges_follow_heap_identity() {
    let mut h = Heap::new(8, 4, 64);
    let k = ByteString::from_bytes(b"next", 8).unwrap();
    let a = h.class_object(1, &[(k.share(), Value::Null)]).unwrap();
    let b = h.class_object(2, &[(k.share(), Value::Null)]).unwrap();
    let c = h.object().unwrap();
    assert_eq!(h.object_class(a), Ok(1));
    assert_eq!(h.object_class(b), Ok(2));
    assert_eq!(h.object_class(c), Ok(0));
    h.set_property(a, &k, &Value::Object(b)).unwrap();
    let root = h.root(&Value::Object(a)).unwrap();
    assert_eq!(h.collect().unwrap().objects, 1);
    assert!(h.is_live(a) && h.is_live(b));
    let mut other = Heap::new(8, 4, 64);
    let foreign = other.class_object(1, &[]).unwrap();
    assert_eq!(h.object_class(foreign), Err(HeapError::Stale));
    h.remove_root(root).unwrap();
    assert_eq!(h.collect().unwrap().objects, 2);
    assert_eq!(h.object_class(a), Err(HeapError::Stale));
}
#[test]
fn class_defaults_not_reference_cells_and_dynamic_rejected() {
    let mut h = Heap::new(8, 4, 64);
    let k = ByteString::from_bytes(b"x", 8).unwrap();
    let bad = ByteString::from_bytes(b"y", 8).unwrap();
    let defaults = [(k.share(), Value::Int(2))];
    let a = h.class_object(1, &defaults).unwrap();
    let b = h.class_object(1, &defaults).unwrap();
    let cell = h.reference_property(a, &k).unwrap();
    h.assign_reference(cell, &Value::Int(9)).unwrap();
    assert!(matches!(h.property(a, b"x").unwrap(), Some(Value::Int(9))));
    assert!(matches!(h.property(b, b"x").unwrap(), Some(Value::Int(2))));
    assert_eq!(
        h.set_property(a, &bad, &Value::Int(5)),
        Err(HeapError::WrongKind)
    );
    assert_eq!(h.unset_property(a, b"x"), Err(HeapError::WrongKind));
    assert_eq!(h.comparison_fields(a).unwrap().1.len(), 1);
}
