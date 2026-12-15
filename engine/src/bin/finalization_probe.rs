#![forbid(unsafe_code)]
use php_rust_engine::{ByteString, CollectionStep, Heap, Value};
fn main() {
    let mut h = Heap::new(8, 1, 64); let o = h.object().unwrap();
    h.set_property(o, &ByteString::from_bytes(b"next", 4).unwrap(), &Value::Object(o)).unwrap();
    h.register_finalizer(o).unwrap(); let w = h.downgrade(o).unwrap();
    let root = h.root(&Value::Object(o)).unwrap(); let mut calls = 0;
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 0));
    println!("reachable:{}:{}", calls, u8::from(h.weak_is_live(w)));
    h.remove_root(root).unwrap(); assert_eq!(h.collect_step().unwrap(), CollectionStep::Finalize(o));
    calls += 1; let saved = h.upgrade_weak(w).unwrap().unwrap(); h.finish_finalizer(o).unwrap();
    assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 0));
    println!("resurrect:{}:{}:{}", calls, u8::from(h.weak_is_live(w)), u8::from(matches!(h.read_root(saved).unwrap(), Value::Object(id) if *id == o)));
    h.remove_root(saved).unwrap(); assert!(matches!(h.collect_step().unwrap(), CollectionStep::Complete(c) if c.objects == 1));
    println!("retire:{}:{}", calls, u8::from(!h.weak_is_live(w)));
}
