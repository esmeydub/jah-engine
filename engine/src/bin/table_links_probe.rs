#![forbid(unsafe_code)]
//! Internal measurement, not a PHP execution or semantic COW benchmark.
use php_rust_engine::{ArrayKey, Heap, PhpArray, ReferenceId, Value};
use std::{hint::black_box, time::Instant};
fn identity(heap: &mut Heap, n: i64) -> ReferenceId {
    let a=heap.root(&Value::Int(n)).unwrap(); let b=heap.root(&Value::Null).unwrap();
    heap.bind_alias(b,a).unwrap();
    match heap.raw_root(a).unwrap() { Value::Reference(id) => *id, _ => panic!("reference") }
}
fn main() {
    let args: Vec<String>=std::env::args().collect();
    assert_eq!(args.len(),5);
    let segmented=match args[1].as_str() {"contiguous"=>false,"segmented"=>true,_=>panic!("mode")};
    let tracked=match args[2].as_str() {"raw"=>false,"tracked"=>true,_=>panic!("ownership")};
    let case=args[3].as_str();
    let n:usize=args[4].parse().unwrap(); assert!((1..=16384).contains(&n));
    let mut heap=Heap::new(64,8,4096); let first=identity(&mut heap,10); let second=identity(&mut heap,20);
    let mut a=if segmented {PhpArray::new_segmented(257)} else {PhpArray::new(257)};
    for _ in 0..257 {a.append(Value::Int(0)).unwrap();}
    let k=ArrayKey::int(0);
    if tracked {heap.bind_table_element(&mut a,k.clone(),first).unwrap();} else {a.set(k.clone(),Value::Reference(first)).unwrap();}
    assert_eq!(heap.tracked_table_element_links(first).unwrap(),tracked as usize);
    let start=Instant::now();
    match case {
        "share"=>for _ in 0..n {let _ = black_box(black_box(&a).share());},
        "split"=>for i in 0..n {let mut b=black_box(&a).share(); b.set(ArrayKey::int(256),Value::Int(i as i64)).unwrap(); let _ = black_box(b);},
        "rebind"=>for i in 0..n {
            let id=if i%2==0 {second}else{first};
            if tracked {let _ = black_box(heap.bind_table_element(&mut a,k.clone(),id).unwrap());}
            else {let _ = black_box(a.set(k.clone(),Value::Reference(id)).unwrap());}
        },
        _=>panic!("case"),
    }
    let elapsed=start.elapsed().as_nanos();
    let expected=if case=="rebind" && n%2==1 {second}else{first};
    assert!(matches!(a.get(&k),Some(Value::Reference(id)) if *id==expected));
    assert_eq!(heap.tracked_table_element_links(first).unwrap(),(tracked && expected==first) as usize);
    assert_eq!(heap.tracked_table_element_links(second).unwrap(),(tracked && expected==second) as usize);
    drop(a); assert_eq!(heap.tracked_table_element_links(first).unwrap(),0); assert_eq!(heap.tracked_table_element_links(second).unwrap(),0);
    println!("{elapsed}");
}
