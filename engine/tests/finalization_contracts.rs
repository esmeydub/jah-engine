#![forbid(unsafe_code)]
use php_rust_engine::{ByteString, CollectionStep, Heap, HeapError, Value};
fn key() -> ByteString { ByteString::from_bytes(b"next", 4).unwrap() }
#[test]
fn weak_does_not_root_and_reuse_cannot_revive_it() {
    let mut h = Heap::new(3, 1, 32);
    let o = h.object().unwrap(); let w = h.downgrade(o).unwrap();
    let r = h.upgrade_weak(w).unwrap().unwrap();
    assert_eq!(h.collect().unwrap().objects, 0);
    h.remove_root(r).unwrap(); assert_eq!(h.collect().unwrap().objects, 1);
    let n = h.object().unwrap(); assert_ne!(o, n);
    assert!(!h.weak_is_live(w)); assert_eq!(h.upgrade_weak(w).unwrap(), None);
    let mut other = Heap::new(3, 1, 32); other.object().unwrap();
    assert_eq!(other.upgrade_weak(h.downgrade(n).unwrap()).unwrap(), None);
}
#[test]
fn reachable_finalizer_not_scheduled() {
    let mut h = Heap::new(4, 1, 32); let o = h.object().unwrap();
    h.register_finalizer(o).unwrap(); let r = h.root(&Value::Object(o)).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 0));
    h.remove_root(r).unwrap();
    assert_eq!(h.collect(), Err(HeapError::FinalizationRequired));
    assert!(h.is_live(o)); assert_eq!(h.collect_step().unwrap(), CollectionStep::Finalize(o));
    assert_eq!(h.collect(), Err(HeapError::FinalizerPending));
    assert_eq!(h.collect_step(), Err(HeapError::FinalizerPending));
    h.finish_finalizer(o).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 1));
}
#[test]
fn resurrection_retraces_and_finalizes_once() {
    let mut h = Heap::new(8, 1, 64); let a = h.object().unwrap(); let b = h.object().unwrap();
    h.set_property(a, &key(), &Value::Object(b)).unwrap();
    h.set_property(b, &key(), &Value::Object(a)).unwrap();
    h.register_finalizer(a).unwrap(); let w = h.downgrade(a).unwrap();
    assert_eq!(h.collect_step().unwrap(), CollectionStep::Finalize(a));
    assert_eq!(h.finish_finalizer(b), Err(HeapError::FinalizerState));
    let saved = h.upgrade_weak(w).unwrap().unwrap();
    h.finish_finalizer(a).unwrap();
    assert_eq!(h.finish_finalizer(a), Err(HeapError::FinalizerState));
    assert_eq!(h.register_finalizer(a), Err(HeapError::FinalizerState));
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 0));
    assert!(h.is_live(a) && h.is_live(b));
    h.remove_root(saved).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 2));
    assert!(!h.weak_is_live(w));
}
#[test]
fn finalizer_can_make_other_object_reachable() {
    let mut h = Heap::new(8, 1, 64); let a = h.object().unwrap(); let b = h.object().unwrap();
    h.register_finalizer(a).unwrap(); h.register_finalizer(b).unwrap();
    assert_eq!(h.collect_step().unwrap(), CollectionStep::Finalize(a));
    let r = h.root(&Value::Object(b)).unwrap(); h.finish_finalizer(a).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 1));
    h.remove_root(r).unwrap(); assert_eq!(h.collect_step().unwrap(), CollectionStep::Finalize(b));
    h.finish_finalizer(b).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 1));
}
#[test]
fn trace_failure_preserves_finalizers_and_graph() {
    let mut h = Heap::new(8, 1, 1); let a = h.object().unwrap(); let b = h.object().unwrap();
    h.set_property(a, &key(), &Value::Object(b)).unwrap(); h.register_finalizer(a).unwrap();
    let r = h.root(&Value::Object(a)).unwrap();
    assert_eq!(h.collect_step(), Err(HeapError::WorkLimit)); assert!(h.is_live(a) && h.is_live(b));
    h.remove_root(r).unwrap(); assert_eq!(h.collect_step().unwrap(), CollectionStep::Finalize(a));
    h.finish_finalizer(a).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 2));
}
#[test]
fn weak_upgrade_limit_and_duplicate_registration() {
    let mut h = Heap::new(1, 1, 16); let o = h.object().unwrap(); let w = h.downgrade(o).unwrap();
    assert_eq!(h.upgrade_weak(w), Err(HeapError::Limit));
    h.register_finalizer(o).unwrap(); assert_eq!(h.register_finalizer(o), Err(HeapError::FinalizerState));
    assert_eq!(h.collect_step().unwrap(), CollectionStep::Finalize(o)); h.finish_finalizer(o).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 1));
    let next = h.object().unwrap(); h.register_finalizer(next).unwrap();
    assert_eq!(h.register_finalizer(o), Err(HeapError::Stale));
}
