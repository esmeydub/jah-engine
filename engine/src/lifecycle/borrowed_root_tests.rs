use super::*;

#[test]
fn trace_storage_retires_with_its_throwable() {
    let mut heap = Heap::new(2, 0, 10);
    let first = heap
        .new_throwable(ThrowableClass::Exception, None, 0, None)
        .unwrap();
    let trace = Trace {
        severity: 1,
        filename: None,
        line: 6,
        frames: b"#0 {main}".to_vec(),
        argument_type_failure: false,
    };
    heap.set_throwable_trace(first, trace).unwrap();
    heap.collect_with_roots(&[&Value::Object(first)]).unwrap();
    assert_eq!(heap.throwable_trace(first).unwrap().line, 6);
    heap.collect().unwrap();
    assert!(heap.throwable_trace(first).is_none());
    let next = heap
        .new_throwable(ThrowableClass::Exception, None, 0, None)
        .unwrap();
    assert_ne!(first, next);
    assert!(heap.throwable_trace(next).is_none());
}

#[test]
fn throwable_causes_share_the_collector_budget() {
    for work in [2, 3] {
        let mut heap = Heap::new(8, 0, work);
        let cause = heap
            .new_throwable(ThrowableClass::Exception, None, 0, None)
            .unwrap();
        let middle = heap
            .new_throwable(ThrowableClass::Error, None, 0, Some(cause))
            .unwrap();
        let outer = heap
            .new_throwable(ThrowableClass::Exception, None, 0, Some(middle))
            .unwrap();
        let root = Value::Object(outer);
        let result = heap.collect_with_roots(&[&root]);
        if work == 2 {
            assert_eq!(result, Err(HeapError::WorkLimit));
        } else {
            assert_eq!(result.unwrap().visited_values, 3);
        }
        assert!(heap.is_live(cause) && heap.is_live(middle) && heap.is_live(outer));
    }
}

#[test]
fn borrowed_and_registered_roots_are_combined() {
    let mut h = Heap::new(16, 4, 64);
    let a = h.object().unwrap();
    let b = h.object().unwrap();
    let c = h.object().unwrap();
    let k = ByteString::from_bytes(b"next", 8).unwrap();
    h.set_property(a, &k, &Value::Object(b)).unwrap();
    let root = h.root(&Value::Object(c)).unwrap();
    let v = Value::Object(a);
    assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects, 0);
    h.remove_root(root).unwrap();
    assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects, 1);
    assert!(h.is_live(a) && h.is_live(b) && !h.is_live(c));
    assert_eq!(h.collect().unwrap().objects, 2);
}
#[test]
fn stale_external_root_and_budget_do_not_sweep() {
    let mut h = Heap::new(8, 4, 2);
    let a = h.object().unwrap();
    let b = h.object().unwrap();
    let mut other = Heap::new(8, 4, 2);
    let foreign = Value::Object(other.object().unwrap());
    assert_eq!(h.collect_with_roots(&[&foreign]), Err(HeapError::Stale));
    let v = Value::Object(a);
    let k = ByteString::from_bytes(b"next", 8).unwrap();
    h.set_property(a, &k, &Value::Object(b)).unwrap();
    assert_eq!(h.collect_with_roots(&[&v, &v]), Err(HeapError::WorkLimit));
    assert!(h.is_live(a) && h.is_live(b));
}
#[test]
fn borrowed_root_can_reach_nested_array_and_reference() {
    let mut h = Heap::new(8, 4, 64);
    let a = h.object().unwrap();
    let r = h.reference_for(&Value::Object(a)).unwrap();
    let mut arr = crate::PhpArray::new_segmented(4);
    arr.append(Value::Reference(r)).unwrap();
    let v = Value::Array(arr);
    assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects, 0);
    assert!(h.is_live(a));
    let c = h.collect().unwrap();
    assert_eq!((c.objects, c.references), (1, 1));
}
#[test]
fn borrowed_collection_respects_finalizers() {
    let mut h = Heap::new(8, 4, 64);
    let a = h.object().unwrap();
    let b = h.object().unwrap();
    h.register_finalizer(a).unwrap();
    let v = Value::Object(a);
    assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects, 1);
    assert!(!h.is_live(b));
    assert_eq!(h.collect(), Err(HeapError::FinalizationRequired));
    assert!(h.is_live(a));
}
