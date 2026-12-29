use super::*;
#[test]
fn compact_tokens() {
    use std::mem::size_of;
    for n in [
        size_of::<Option<ObjectId>>(),
        size_of::<Option<WeakObjectId>>(),
        size_of::<Option<RootId>>(),
        size_of::<Option<ReferenceId>>(),
    ] {
        assert_eq!(n, size_of::<u64>());
    }
}
#[test]
fn display_reuse_is_not_identity() {
    let mut h = Heap::new(1, 0, 32);
    let a = h.object().unwrap();
    let weak = h.downgrade(a).unwrap();
    let handle = h.object_display_handle(a).unwrap();
    h.collect().unwrap();
    let b = h.object().unwrap();
    assert_ne!(a, b);
    assert_eq!(h.object_display_handle(b).unwrap(), handle);
    assert_eq!(h.upgrade_weak(weak).unwrap(), None);
    assert_eq!(h.object_display_handle(a), Err(HeapError::Stale));
}
#[test]
fn foreign_roots_and_cells() {
    let mut a = Heap::new(3, 0, 64);
    let mut b = Heap::new(3, 0, 64);
    let mut ids = vec![];
    for h in [&mut a, &mut b] {
        let x = h.root(&Value::Int(1)).unwrap();
        let y = h.root(&Value::Null).unwrap();
        h.bind_alias(y, x).unwrap();
        ids.push(x);
    }
    assert!(matches!(b.raw_root(ids[0]), Err(HeapError::Stale)));
    assert!(matches!(
        b.dereference(a.raw_root(ids[0]).unwrap()),
        Err(HeapError::Stale)
    ));
}
#[test]
fn alias_capacity_is_atomic() {
    let limits = HeapLimits {
        slots: 2,
        fields: 0,
        work: 64,
    };
    let mut h = Heap::with_limits(limits);
    assert_eq!(h.limits(), limits);
    let a = h.root(&Value::Int(4)).unwrap();
    let b = h.root(&Value::Int(7)).unwrap();
    assert_eq!(h.bind_alias(a, b), Err(HeapError::Limit));
    assert!(matches!(h.raw_root(a), Ok(Value::Int(4))));
    assert!(matches!(h.raw_root(b), Ok(Value::Int(7))));
}
#[test]
fn failed_root_reverts_link() {
    let mut h = Heap::new(3, 0, 64);
    let a = h.root(&Value::Int(1)).unwrap();
    let b = h.root(&Value::Null).unwrap();
    h.bind_alias(a, b).unwrap();
    let Value::Reference(id) = *h.raw_root(a).unwrap() else {
        panic!()
    };
    assert_eq!(h.root(&Value::Reference(id)), Err(HeapError::Limit));
    assert_eq!(h.direct_reference_links(id).unwrap().roots(), 2);
    h.assign_root(a, &Value::Int(12)).unwrap();
    assert!(matches!(h.read_root(b), Ok(Value::Int(12))));
}
#[test]
fn weak_map_fixed_point_and_budget() {
    let mut h = Heap::new(4, 0, 256);
    let [map, a, b, c] = std::array::from_fn(|_| h.object().unwrap());
    let [vm, va, vb, vc] = [map, a, b, c].map(Value::Object);
    let edges = || vec![(map, b, &vc), (map, a, &vb)];
    assert_eq!(
        h.collect_units(vec![&vm, &va], edges(), &[], 1),
        Err(HeapError::Limit)
    );
    assert_eq!(h.live_slots(), 4);
    h.collect_units(vec![&vm, &va], edges(), &[], 256).unwrap();
    assert!(h.is_live(c));
    h.collect_units(vec![&vm], edges(), &[], 256).unwrap();
    assert_eq!(h.live_slots(), 1);
    assert!(h.is_live(map));
}
