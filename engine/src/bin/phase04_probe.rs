#![forbid(unsafe_code)]
use php_rust_engine::{ByteString, PackedValues, Value};
use std::{fmt::Write, hint::black_box, mem::{align_of, size_of}, time::Instant};

fn hex(bytes: &[u8]) -> String {
    let mut s = String::new();
    for b in bytes { write!(&mut s, "{b:02x}").expect("format"); }
    s
}
fn emit(value: Value) {
    let kind = value.kind();
    match value {
        Value::Null => println!("{kind}:null"),
        Value::Bool(x) => println!("{kind}:{}", u8::from(x)),
        Value::Int(x) => println!("{kind}:{x}"),
        Value::Float(x) => println!("{kind}:{:016x}", x.to_bits()),
        Value::Bytes(x) => println!("{kind}:{}:{}", x.len(), hex(x.as_bytes())),
        Value::Undefined => println!("{kind}"),
        Value::Array(_) | Value::Object(_) | Value::Reference(_) => panic!("outside phase04 fixture"),
    }
}
fn semantic() {
    emit(Value::Null);
    emit(Value::Bool(false)); emit(Value::Bool(true));
    emit(Value::Int(i64::MIN)); emit(Value::Int(i64::MAX));
    for x in [0.0, -0.0, 1.5, f64::INFINITY, f64::NEG_INFINITY] { emit(Value::Float(x)); }
    let mut s = ByteString::from_bytes(&[0, 255, 65], 64).unwrap();
    s.append(&[128, 0, 66]).unwrap();
    let mut copy = s.try_copy().unwrap();
    copy.set_byte(2, 90).unwrap();
    emit(Value::Bytes(s)); emit(Value::Bytes(copy));
    emit(Value::Bytes(ByteString::new(0)));
    let mut slots = PackedValues::new(3);
    slots.push(Value::Int(7)).unwrap();
    slots.push(Value::Bool(true)).unwrap();
    emit(slots.replace(0, Value::Int(9)).unwrap());
    emit(slots.pop().unwrap()); emit(slots.pop().unwrap());
}
fn bench() {
    println!("LAYOUT Value size={} align={}", size_of::<Value>(), align_of::<Value>());
    println!("LAYOUT ByteString size={} align={}", size_of::<ByteString>(), align_of::<ByteString>());
    println!("LAYOUT PackedValues size={} align={}", size_of::<PackedValues>(), align_of::<PackedValues>());
    println!("case,n,round,elapsed_ns,capacity_changes,final_capacity,checksum");
    let piece = *b"0123456789abcdef";
    for n in [4096usize, 65536, 262144] {
        for round in 0..=7 {
            for case in if round % 2 == 0 { ["bytes_growth", "bytes_reserved", "slots_growth", "slots_reserved"] } else { ["slots_reserved", "slots_growth", "bytes_reserved", "bytes_growth"] } {
                let mut changes = 0usize;
                let start = Instant::now();
                let (cap, check, elapsed) = if case.starts_with("bytes") {
                    let mut s = if case == "bytes_reserved" { ByteString::with_capacity(n*16, n*16).unwrap() } else { ByteString::new(n*16) };
                    for _ in 0..n {
                        let before = s.capacity();
                        s.append(black_box(&piece)).unwrap();
                        if before != s.capacity() { changes += 1; }
                    }
                    let elapsed = start.elapsed().as_nanos();
                    let check: u64 = black_box(s.as_bytes()).iter().map(|&b| u64::from(b)).sum();
                    assert_eq!(s.len(), n*16);
                    assert_eq!(check, n as u64 * piece.iter().map(|&b| u64::from(b)).sum::<u64>());
                    (s.capacity(), check, elapsed)
                } else {
                    let mut s = if case == "slots_reserved" { PackedValues::with_capacity(n, n).unwrap() } else { PackedValues::new(n) };
                    for i in 0..n {
                        let before = s.capacity();
                        s.push(Value::Int(black_box(i as i64))).unwrap();
                        if before != s.capacity() { changes += 1; }
                    }
                    let elapsed = start.elapsed().as_nanos();
                    let check: u64 = black_box(s.as_slice()).iter().map(|v| match v { Value::Int(x) => *x as u64, _ => panic!("invalid slot") }).sum();
                    assert_eq!(s.len(), n);
                    assert_eq!(check, n as u64 * (n as u64 - 1) / 2);
                    (s.capacity(), check, elapsed)
                };
                if round != 0 { println!("{case},{n},{round},{elapsed},{changes},{cap},{check}"); }
            }
        }
    }
}
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("semantic") => semantic(), Some("bench") => bench(),
        _ => { eprintln!("usage: phase04_probe semantic|bench"); std::process::exit(2); }
    }
}
