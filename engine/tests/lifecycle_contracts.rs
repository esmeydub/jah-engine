#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey, ByteString, Heap, HeapError, PhpArray, Value};
fn key(name: &[u8]) -> ByteString { ByteString::from_bytes(name,64).unwrap() }
fn number(v: &Value) -> i64 { if let Value::Int(n)=v { *n } else { panic!("integer expected") } }
#[test]
fn aliases_and_value_assignment() {
    let mut h=Heap::new(16,4,128);
    let a=h.root(&Value::Int(10)).unwrap(); let b=h.root(&Value::Null).unwrap();
    let c=h.root(&Value::Null).unwrap();
    h.bind_alias(b,a).unwrap();
    let raw=h.raw_root(a).unwrap().share();
    h.assign_root(c,&raw).unwrap();
    h.assign_root(b,&Value::Int(20)).unwrap();
    assert_eq!(number(h.read_root(a).unwrap()),20);
    assert_eq!(number(h.read_root(b).unwrap()),20);
    assert_eq!(number(h.read_root(c).unwrap()),10);
    h.remove_root(a).unwrap(); assert_eq!(h.collect().unwrap().references,0);
    h.remove_root(b).unwrap(); assert_eq!(h.collect().unwrap().references,1);
    assert!(matches!(h.dereference(&raw),Err(HeapError::Stale)));
}
#[test]
fn objects_shared_by_identity() {
    let mut h=Heap::new(16,2,128); let o=h.object().unwrap();
    let a=h.root(&Value::Object(o)).unwrap(); let b=h.root(&Value::Object(o)).unwrap();
    h.set_property(o,&key(b"value"),&Value::Int(20)).unwrap();
    for r in [a,b] { assert!(matches!(h.read_root(r).unwrap(),Value::Object(x) if *x==o)); }
    assert_eq!(number(h.property(o,b"value").unwrap().unwrap()),20);
    h.remove_root(a).unwrap(); assert_eq!(h.collect().unwrap().objects,0);
    h.remove_root(b).unwrap(); assert_eq!(h.collect().unwrap().objects,1);
    let o2=h.object().unwrap(); assert_ne!(o,o2); assert!(!h.is_live(o));
    assert!(matches!(h.property(o,b"value"),Err(HeapError::Stale)));
}
#[test]
fn reachable_and_unreachable_cycles() {
    let mut h=Heap::new(16,4,128); let a=h.object().unwrap();let b=h.object().unwrap();
    let root=h.root(&Value::Object(a)).unwrap();
    h.set_property(a,&key(b"next"),&Value::Object(b)).unwrap();
    h.set_property(b,&key(b"next"),&Value::Object(a)).unwrap();
    assert_eq!(h.collect().unwrap().objects,0); assert!(h.is_live(b));
    h.remove_root(root).unwrap(); assert_eq!(h.collect().unwrap().objects,2);
    assert!(!h.is_live(a) && !h.is_live(b)); assert_eq!(h.live_slots(),0);
}
#[test]
fn array_reference_cycle_and_cow_edges() {
    let mut h=Heap::new(16,4,128);let a=h.root(&Value::Null).unwrap();let b=h.root(&Value::Null).unwrap();
    h.bind_alias(b,a).unwrap();let r=h.raw_root(a).unwrap().share();
    let mut arr=PhpArray::new(4);arr.append(r.share()).unwrap();
    h.assign_root(a,&Value::Array(arr)).unwrap();
    let mut separate=match h.read_root(a).unwrap(){Value::Array(x)=>x.share(),_=>panic!()};
    separate.append(Value::Int(42)).unwrap();
    let outside=h.root(&Value::Array(separate)).unwrap();
    h.remove_root(a).unwrap();h.remove_root(b).unwrap();
    assert_eq!(h.collect().unwrap().references,0);
    let original=h.dereference(&r).unwrap();
    assert!(matches!(original,Value::Array(x) if x.len()==1));
    h.remove_root(outside).unwrap();assert_eq!(h.collect().unwrap().references,1);
    assert!(matches!(h.dereference(&r),Err(HeapError::Stale)));
}
#[test]
fn stale_foreign_and_limits_are_rejected() {
    let mut h=Heap::new(3,1,32);let mut other=Heap::new(3,1,32);let o=other.object().unwrap();
    assert_eq!(h.root(&Value::Object(o)),Err(HeapError::Stale));
    let mut arr=PhpArray::new(2);arr.append(Value::Object(o)).unwrap();
    assert_eq!(h.root(&Value::Array(arr)),Err(HeapError::Stale));
    let x=h.object().unwrap();let a=h.root(&Value::Int(7)).unwrap();let b=h.root(&Value::Int(8)).unwrap();
    assert_eq!(h.bind_alias(b,a),Err(HeapError::Limit));
    assert_eq!(number(h.read_root(a).unwrap()),7);assert_eq!(number(h.read_root(b).unwrap()),8);
    h.set_property(x,&key(b"a"),&Value::Int(1)).unwrap();
    assert_eq!(h.set_property(x,&key(b"b"),&Value::Int(2)),Err(HeapError::Limit));
    assert_eq!(number(h.property(x,b"a").unwrap().unwrap()),1);
    h.remove_root(b).unwrap();assert!(matches!(h.raw_root(b),Err(HeapError::Stale)));
}
#[test]
fn trace_budget_failure_is_non_destructive() {
    let mut h=Heap::new(8,4,2);let a=h.object().unwrap();let b=h.object().unwrap();let c=h.object().unwrap();
    let root=h.root(&Value::Object(a)).unwrap();
    h.set_property(a,&key(b"next"),&Value::Object(b)).unwrap();
    h.set_property(b,&key(b"next"),&Value::Object(c)).unwrap();
    assert_eq!(h.collect(),Err(HeapError::WorkLimit));assert!(h.is_live(a)&&h.is_live(b)&&h.is_live(c));
    h.remove_root(root).unwrap();assert_eq!(h.collect().unwrap().objects,3);
}
#[test]
fn array_nested_identity_and_binary_fields() {
    let mut h=Heap::new(16,4,128);let o=h.object().unwrap();
    h.set_property(o,&key(b"\0\xff"),&Value::Int(17)).unwrap();
    let mut arr=PhpArray::new(2);arr.set(ArrayKey::bytes(b"x"),Value::Object(o)).unwrap();
    let r=h.root(&Value::Array(arr)).unwrap();assert_eq!(h.collect().unwrap().objects,0);
    assert_eq!(number(h.property(o,b"\0\xff").unwrap().unwrap()),17);
    h.remove_root(r).unwrap();assert_eq!(h.collect().unwrap().objects,1);
}
#[test]
fn rebind_alias_leaves_old_group_intact() {
    let mut h=Heap::new(16,1,128);
    let a=h.root(&Value::Int(1)).unwrap();let b=h.root(&Value::Null).unwrap();let c=h.root(&Value::Null).unwrap();
    let d=h.root(&Value::Int(9)).unwrap();h.bind_alias(b,a).unwrap();h.bind_alias(c,a).unwrap();
    h.bind_alias(b,d).unwrap();h.assign_root(b,&Value::Int(10)).unwrap();
    assert_eq!(number(h.read_root(a).unwrap()),1);assert_eq!(number(h.read_root(c).unwrap()),1);
    assert_eq!(number(h.read_root(d).unwrap()),10);
}
#[test]
fn sparse_graph_collects_only_unreachable_component() {
    let mut h=Heap::new(128,2,512);let mut nodes=Vec::new();for _ in 0..64{nodes.push(h.object().unwrap());}
    for i in 0..64 {let start=(i/16)*16;let next=start+(i+1-start)%16;h.set_property(nodes[i],&key(b"next"),&Value::Object(nodes[next])).unwrap();}
    let a=h.root(&Value::Object(nodes[0])).unwrap();let b=h.root(&Value::Object(nodes[32])).unwrap();
    assert_eq!(h.collect().unwrap().objects,32);
    for (i,&o) in nodes.iter().enumerate(){assert_eq!(h.is_live(o),i<16||(32..48).contains(&i));}
    h.remove_root(a).unwrap();assert_eq!(h.collect().unwrap().objects,16);
    h.remove_root(b).unwrap();assert_eq!(h.collect().unwrap().objects,16);
    assert_eq!(h.live_slots(),0);
}
