#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey as K, IntegerValues, PackedValues, PhpArray, Value};
use std::{hint::black_box, time::Instant};
fn num(v: Option<&Value>) -> i64 { match v { Some(Value::Int(n)) => *n, _ => panic!("integer expected") } }
fn sum_general(v: &PackedValues) -> i64 { v.as_slice().iter().map(|x|num(Some(x))).sum() }
fn array(mode: &str, n: usize, copies: usize) -> (u128,i64) {
    let mut a=PhpArray::new(n);
    for i in 0..n { a.append(Value::Int(i as i64)).unwrap(); }
    let original=a.share();
    let t=Instant::now();
    if mode=="prepared" { assert!(a.prepare_segmented().unwrap()); }
    else { assert_eq!(mode,"contiguous"); }
    let mut sum=0;
    for j in 0..copies {
        let mut b=black_box(a.share()); let i=(j*257)%n;
        b.set(K::int(i as i64),Value::Int(-1)).unwrap();
        sum+=num(b.get(&K::int(i as i64))); black_box(&b);
    }
    let ns=t.elapsed().as_nanos();
    for i in 0..n { let k=K::int(i as i64); assert_eq!(num(a.get(&k)),i as i64); assert_eq!(num(original.get(&k)),i as i64); }
    assert_eq!(sum,-(copies as i64)); (ns,sum)
}
fn slots(mode: &str,n:usize) -> (u128,i64) {
    let t=Instant::now();
    let (ns,sum) = if mode=="general" {
        let mut a=PackedValues::with_capacity(n,n).unwrap();
        for i in 0..n { a.push(Value::Int(black_box(i as i64))).unwrap(); }
        black_box(&a); (t.elapsed().as_nanos(),sum_general(&a))
    } else {
        let mut a=IntegerValues::with_capacity(n,n).unwrap();
        for i in 0..n { a.push(black_box(i as i64)).unwrap(); }
        if mode=="widen" {
            let b=a.try_into_general().unwrap(); black_box(&b); (t.elapsed().as_nanos(),sum_general(&b))
        } else { assert_eq!(mode,"integer"); black_box(&a); (t.elapsed().as_nanos(),a.as_slice().iter().sum()) }
    };
    assert_eq!(sum,n as i64*(n as i64-1)/2); (ns,sum)
}
fn main() {
    let args:Vec<_>=std::env::args().collect(); assert_eq!(args.len(),5);
    let case=&args[1]; let mode=&args[2]; let n:usize=args[3].parse().unwrap(); let copies:usize=args[4].parse().unwrap();
    assert!((1..=262144).contains(&n)); assert!(copies<=64);
    let (ns,sum)=match case.as_str() { "prepare"=>array(mode,n,copies),"slots"=>slots(mode,n),_=>panic!("unknown case") };
    println!("{case},{mode},{n},{copies},{ns},{sum}");
}
