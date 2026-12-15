#![forbid(unsafe_code)]
use php_rust_engine::Value;
use php_rust_engine::execution::{execute, Instruction as I, Limits, Op};
use std::time::Instant;
use std::hint::black_box;
fn limits(steps: usize) -> Limits { Limits { slots: 16, instructions: 128, steps, string_bytes: 1024 } }
fn c(dst: usize, value: Value) -> I { I::Const { dst, value } }
fn b(dst: usize, op: Op, left: usize, right: usize) -> I { I::Binary { dst, op, left, right } }
fn sum_program(n: i64) -> [I; 10] {
    [c(0,Value::Int(0)), c(1,Value::Int(0)), c(2,Value::Int(n)), c(3,Value::Int(1)),
     b(4,Op::Less,0,2), I::JumpIfFalse{src:4,target:9}, b(1,Op::Add,1,0), b(0,Op::Add,0,3), I::Jump{target:4}, I::Return{src:1}]
}

fn batch(program: &[I], l: Limits, count: usize, expected: i64) -> u128 {
    let start = Instant::now();
    for _ in 0..count {
        let result = black_box(execute(black_box(program), 5, l).unwrap());
        let Value::Int(value) = result else { panic!("expected integer") };
        assert_eq!(value, expected);
        black_box(value);
    }
    start.elapsed().as_nanos()
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(args.len(), 3);
    assert_eq!(args[1], "bench");
    let n: i64 = args[2].parse().unwrap();
    let (count, warmup) = match n { 4096 => (64, 8), 65536 => (8, 2), 262144 => (2, 1), _ => panic!("invalid size") };
    let program = sum_program(n);
    let l = limits(usize::try_from(n * 5 + 10).unwrap());
    let expected = n * (n - 1) / 2;
    let warmup_ns = batch(&program, l, warmup, expected);
    let elapsed_ns = batch(&program, l, count, expected);
    println!("{n},{elapsed_ns},{expected},{count},{warmup_ns},{warmup}");
}
