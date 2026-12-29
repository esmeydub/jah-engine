use super::*;

#[test]
fn closure_keeps_captured_heap_identity_alive_until_unreachable() {
    let mut heap = Heap::new(16, 4, 1024);
    let captured = heap.object().expect("capture object");
    let closure = heap
        .create_closure(4, vec![(2, Value::Object(captured))])
        .expect("closure environment");
    let strong = Value::Object(closure);
    heap.collect_with_roots(&[&strong]).expect("trace capture");
    assert!(
        heap.is_live(captured),
        "closure must keep captured object alive"
    );
    assert!(heap.is_live(closure), "closure identity is reachable");
    heap.collect().expect("retire unreachable environment");
    assert!(!heap.is_live(closure));
    assert!(!heap.is_live(captured));
}

#[test]
fn captured_reference_cell_survives_creator_root_release() {
    let mut heap = Heap::new(16, 4, 512);
    let reference = heap.reference_for(&Value::Int(4)).expect("cell");
    let closure = heap
        .create_closure(2, vec![(0, Value::Reference(reference))])
        .expect("closure");
    let root = heap.root(&Value::Object(closure)).expect("root");
    heap.collect().expect("retain environment");
    assert!(matches!(
        heap.dereference(&Value::Reference(reference)).unwrap(),
        Value::Int(4)
    ));
    heap.assign_reference(reference, &Value::Int(9))
        .expect("write shared cell");
    let captures = heap.closure_captures(closure).unwrap().unwrap();
    assert!(matches!(&captures[0].1, Value::Reference(id) if *id == reference));
    assert!(matches!(
        heap.dereference(&captures[0].1).unwrap(),
        Value::Int(9)
    ));
    heap.remove_root(root).expect("remove root");
    heap.collect().expect("retire environment");
    assert!(!heap.is_live(closure));
    assert!(matches!(
        heap.dereference(&Value::Reference(reference)),
        Err(HeapError::Stale)
    ));
}

#[test]
fn flat_table_reference_is_not_eagerly_retired_while_closure_owns_it() {
    let mut heap = Heap::new(16, 4, 512);
    let table = PhpArray::new(8);
    let reference = heap.reference_flat_vm_table(&table).expect("table cell");
    let closure = heap
        .create_closure(1, vec![(0, Value::Reference(reference))])
        .expect("closure");
    heap.release_flat_vm_table_if_unbound(reference)
        .expect("retain closure edge");
    assert!(matches!(
        heap.dereference(&Value::Reference(reference)).unwrap(),
        Value::Array(_)
    ));
    let root = heap.root(&Value::Object(closure)).expect("root");
    heap.collect().expect("retain array by reference");
    assert!(matches!(
        heap.dereference(&Value::Reference(reference)).unwrap(),
        Value::Array(_)
    ));
    heap.remove_root(root).expect("remove closure root");
    heap.collect().expect("retire reference and closure");
    assert!(matches!(
        heap.dereference(&Value::Reference(reference)),
        Err(HeapError::Stale)
    ));
}

#[test]
fn closure_environment_retains_an_independent_value_snapshot() {
    let mut heap = Heap::new(12, 2, 256);
    let original = Value::Int(3);
    let id = heap
        .create_closure(1, vec![(2, original.share())])
        .expect("create");
    let local_invocation_copy = Value::Int(4);
    assert!(matches!(local_invocation_copy, Value::Int(4)));
    assert!(matches!(original, Value::Int(3)));
    let entries = heap.closure_captures(id).expect("read").expect("closure");
    assert_eq!(entries.len(), 1);
    assert!(matches!(&entries[0].1, Value::Int(3)));
}
