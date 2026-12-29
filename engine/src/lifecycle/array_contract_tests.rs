use super::{direct_links::BindingKind, Heap};
use crate::{ArrayKey, PhpArray, Value};

#[test]
fn register_underflow_is_atomic() {
    let mut h = Heap::new(64, 8, 4096);
    let id = h.reference_for(&Value::Null).unwrap();
    assert!(h
        .transition_direct_link(BindingKind::Register, Some(id), None)
        .is_err());
    assert_eq!(h.direct_reference_links(id).unwrap().total(), 0);
}
#[test]
fn failed_rebind_preserves_endpoint() {
    let mut h = Heap::new(64, 8, 4096);
    let mut other = Heap::new(64, 8, 4096);
    let id = h.reference_for(&Value::Int(1)).unwrap();
    let foreign = other.reference_for(&Value::Int(2)).unwrap();
    h.transition_direct_link(BindingKind::Root, None, Some(id))
        .unwrap();
    assert!(h
        .transition_direct_link(BindingKind::Root, Some(id), Some(foreign))
        .is_err());
    assert_eq!(h.direct_reference_links(id).unwrap().roots(), 1);
}
fn replace(mut table: PhpArray, k: ArrayKey) {
    let mut h = Heap::new(64, 8, 4096);
    let id = h.reference_for(&Value::Int(1)).unwrap();
    h.bind_table_element(&mut table, ArrayKey::int(0), id)
        .unwrap();
    table.set(k.clone(), Value::Int(3)).unwrap();
    let snapshot = table.share();
    assert!(matches!(
        table.set(k.clone(), Value::Int(5)),
        Ok(Some(Value::Int(3)))
    ));
    assert!(matches!(
        table.set(k.clone(), Value::Null),
        Ok(Some(Value::Int(5)))
    ));
    assert!(matches!(snapshot.get(&k), Some(Value::Int(3))));
    assert_eq!(h.tracked_table_element_links(id).unwrap(), 2);
    table.set(ArrayKey::int(0), Value::Int(0)).unwrap();
    assert_eq!(h.tracked_table_element_links(id).unwrap(), 1);
}
#[test]
fn mixed_scalar_at_capacity() {
    replace(PhpArray::new(2), ArrayKey::bytes(b"x"));
}
#[test]
fn packed_scalar_at_capacity() {
    replace(PhpArray::new(2), ArrayKey::int(1));
}
#[test]
fn segmented_scalar_at_capacity() {
    replace(PhpArray::new_segmented(2), ArrayKey::int(1));
}
#[test]
fn sparse_scalar_at_capacity() {
    replace(PhpArray::new(2), ArrayKey::int(-8));
}
