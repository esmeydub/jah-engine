use php_rust_engine::{ByteString, Value};
use php_rust_engine::execution::{execute, Instruction as I, Limits, Op, Error};
use std::time::Instant;
use std::hint::black_box;
fn limits(steps: usize) -> Limits { Limits { slots: 16, instructions: 128, steps, string_bytes: 1024 } }
fn c(dst: usize, value: Value) -> I { I::Const { dst, value } }
fn b(dst: usize, op: Op, left: usize, right: usize) -> I { I::Binary { dst, op, left, right } }
fn bytes(s: &[u8]) -> Value { Value::Bytes(ByteString::from_bytes(s, 1024).unwrap()) }
fn print_value(v: Value) { match v {
    Value::Int(x) => println!("integer:{x}"), Value::Float(x) => println!("double:{:016x}", x.to_bits()),
    Value::Bool(x) => println!("boolean:{}", u8::from(x)), Value::Null => println!("NULL:null"),
    Value::Bytes(x) => { print!("string:{}:",x.len()); for v in x.as_bytes() { print!("{v:02x}"); } println!(); },
    _ => panic!("unsupported observation"),
} }
fn calc(op: Op, a: Value, z: Value) {
    let program = [c(0,a),c(1,z),b(2,op,0,1),I::Return{src:2}];
    match execute(&program,3,limits(10)) {
        Ok(v) => print_value(v), Err(Error::DivisionByZero | Error::ModuloByZero) => println!("DivisionByZeroError"),
        Err(e) => panic!("unexpected VM error {e:?}"),
    }
}
fn sum_program(n: i64) -> [I; 10] {
    [c(0,Value::Int(0)), c(1,Value::Int(0)), c(2,Value::Int(n)), c(3,Value::Int(1)),
     b(4,Op::Less,0,2), I::JumpIfFalse{src:4,target:9}, b(1,Op::Add,1,0), b(0,Op::Add,0,3), I::Jump{target:4}, I::Return{src:1}]
}
fn semantic() {
    use Op::*;
    calc(Add,Value::Int(7),Value::Int(5));
    calc(Sub,Value::Int(-7),Value::Int(5));
    calc(Mul,Value::Int(-7),Value::Int(5));
    calc(Add,Value::Int(i64::MAX),Value::Int(1));
    calc(Sub,Value::Int(i64::MIN),Value::Int(1));
    calc(Mul,Value::Int(i64::MAX),Value::Int(2));
    calc(Div,Value::Int(6),Value::Int(3));
    calc(Div,Value::Int(7),Value::Int(3));
    calc(Div,Value::Int(i64::MIN),Value::Int(-1));
    calc(Div,Value::Float(6.0),Value::Int(3));
    calc(Div,Value::Int(1),Value::Float(-0.0));
    calc(Mod,Value::Int(-7),Value::Int(3));
    calc(Mod,Value::Int(i64::MIN),Value::Int(-1));
    calc(Mod,Value::Int(1),Value::Int(0));
    calc(StrictEq,Value::Int(1),Value::Float(1.0));
    calc(StrictEq,Value::Float(-0.0),Value::Float(0.0));
    calc(StrictEq,Value::Null,Value::Null);
    calc(StrictEq,Value::Bool(true),Value::Int(1));
    calc(StrictEq,bytes(b"\0\xff"),bytes(b"\0\xff"));
    calc(Concat,bytes(b"\0\xff"),bytes(b"A\x80"));
    calc(Less,Value::Int(-4),Value::Float(-3.5));
    let branch = [c(0,bytes(b"0")),c(1,Value::Int(9)),I::JumpIfFalse{src:0,target:4},c(1,Value::Int(10)),I::Return{src:1}];
    print_value(execute(&branch,2,limits(10)).unwrap());
    print_value(execute(&sum_program(1000),5,limits(5010)).unwrap());
}
fn bench(n: i64) {
    assert!((1..=262144).contains(&n));
    let program = sum_program(n);
    let l = limits(usize::try_from(n*5+10).unwrap());
    let start=Instant::now();
    let v=black_box(execute(black_box(&program),5,l).unwrap());
    let ns=start.elapsed().as_nanos();
    let Value::Int(checksum)=v else { panic!("expected integer") };
    assert_eq!(checksum,n*(n-1)/2);
    println!("{n},{ns},{checksum}");
}
fn main() {
    let args:Vec<String>=std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("semantic") => semantic(), Some("bench") => bench(args.get(2).expect("size").parse().unwrap()),
        _ => panic!("usage: execution_probe semantic | bench N"),
    }
}
