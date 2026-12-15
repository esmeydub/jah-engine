#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey, PhpArray, Value};
use std::{hint::black_box, time::Instant};
const COUNT: i64 = 65_536;
const WARM: i64 = 4_096;
fn int(v: Option<&Value>) -> i64 {
    match v { Some(Value::Int(x)) => *x, _ => panic!("expected integer") }
}
// Same operation sequence as phase05_probe's exclusive case.
fn batch(a: &mut PhpArray, first: &ArrayKey, last: &ArrayKey, count: i64) -> i64 {
    let mut sum = 0;
    for _ in 0..count {
        a.set(first.clone(), Value::Int(-1)).unwrap();
        sum += int(a.get(first)) + int(a.get(last));
        a.set(first.clone(), Value::Int(0)).unwrap();
        black_box(&*a);
    }
    sum
}
fn main() {
    let n: usize = std::env::args().nth(1).expect("size").parse().expect("integer size");
    assert!(matches!(n, 4096 | 65536 | 262144));
    let first = ArrayKey::int(0);
    let last = ArrayKey::int(n as i64 - 1);
    for round in 0..=7 {
        let mut a = PhpArray::new(n);
        for i in 0..n { a.append(Value::Int(i as i64)).unwrap(); }
        let warm = batch(&mut a, &first, &last, black_box(WARM));
        assert_eq!(warm, WARM * (n as i64 - 2));
        assert_eq!(int(a.get(&first)), 0);
        let start = Instant::now();
        let sum = batch(&mut a, &first, &last, black_box(COUNT));
        let ns = start.elapsed().as_nanos();
        assert_eq!(sum, COUNT * (n as i64 - 2));
        assert_eq!(int(a.get(&first)), 0);
        assert_eq!(int(a.get(&last)), n as i64 - 1);
        assert_eq!(a.len(), n);
        // Round zero is a recorded, non-gating warmup.
        println!("{n},{round},{ns},{sum},{COUNT},{WARM},{warm}");
    }
}
