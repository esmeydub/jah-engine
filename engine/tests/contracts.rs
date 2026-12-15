#![forbid(unsafe_code)]
use php_rust_engine::{ByteString, DataError, PackedValues, Value};

#[test]
fn binary_strings_and_boundaries() {
    let mut s = ByteString::from_bytes(&[0, 255, 128, 65], 6).unwrap();
    s.append(&[0, 66]).unwrap();
    assert_eq!(s.as_bytes(), &[0, 255, 128, 65, 0, 66]);
    assert_eq!(s.append(&[1]), Err(DataError::LimitExceeded));
    assert_eq!(s.set_byte(6, 0), Err(DataError::OutOfBounds));
    assert_eq!(s.as_bytes(), &[0, 255, 128, 65, 0, 66]);
    s.set_byte(1, 127).unwrap();
    assert_eq!(s.as_bytes()[1], 127);
    assert_eq!(ByteString::new(0).append(&[1]), Err(DataError::LimitExceeded));
    assert!(ByteString::with_capacity(2, 1).is_err());
}
#[test]
fn ownership_transfer_and_copy() {
    let original = ByteString::from_bytes(b"abc", 8).unwrap();
    let cap = original.capacity();
    let mut copy = original.try_copy().unwrap();
    copy.set_byte(0, b'z').unwrap();
    assert_eq!(original.as_bytes(), b"abc");
    assert_eq!(copy.as_bytes(), b"zbc");
    let moved = original.try_into_bytes().unwrap();
    assert_eq!(moved.as_slice(), b"abc");
    assert_eq!(moved.capacity(), cap);
}
#[test]
fn local_reuse() {
    let mut s = ByteString::with_capacity(64, 64).unwrap();
    s.append(b"abc").unwrap();
    let cap = s.capacity();
    s.clear();
    assert!(s.is_empty());
    s.append(b"def").unwrap();
    assert_eq!(s.capacity(), cap);
    assert_eq!(s.as_bytes(), b"def");
}
#[test]
fn value_kinds_and_float_bits() {
    assert_eq!(Value::Undefined.kind(), "undefined");
    assert_eq!(Value::Null.kind(), "NULL");
    assert_eq!(Value::Int(i64::MIN).kind(), "integer");
    assert_eq!(Value::Int(i64::MAX).kind(), "integer");
    assert_eq!(Value::Bool(false).kind(), "boolean");
    for f in [-0.0f64, f64::INFINITY, f64::NEG_INFINITY, f64::from_bits(0x7ff8000000000001)] {
        match Value::Float(f).try_copy().unwrap() {
            Value::Float(x) => assert_eq!(x.to_bits(), f.to_bits()),
            _ => panic!("wrong variant"),
        }
    }
}
#[test]
fn slots_preserve_values_on_rejection() {
    let mut p = PackedValues::with_capacity(1, 2).unwrap();
    p.push(Value::Int(42)).unwrap();
    p.push(Value::Null).unwrap();
    assert!(matches!(p.push(Value::Int(9)), Err((DataError::LimitExceeded, Value::Int(9)))));
    assert!(matches!(p.replace(2, Value::Bool(true)), Err((DataError::OutOfBounds, Value::Bool(true)))));
    assert!(matches!(p.replace(0, Value::Int(7)), Ok(Value::Int(42))));
    assert!(matches!(p.get(0), Some(Value::Int(7))));
    assert!(p.get(2).is_none());
    assert!(matches!(p.pop(), Some(Value::Null)));
    assert!(matches!(p.pop(), Some(Value::Int(7))));
    assert!(p.pop().is_none());
    assert!(p.is_empty());
}
#[test]
fn randomized_append_against_fixed_reference() {
    let mut x = 8427u64;
    let mut s = ByteString::new(4096);
    let mut reference = [0u8; 4096];
    for i in 0..reference.len() {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        let b = (x >> 32) as u8;
        reference[i] = b;
        s.append(&[b]).unwrap();
        assert_eq!(s.as_bytes(), &reference[..=i]);
    }
    assert_eq!(s.append(b"x"), Err(DataError::LimitExceeded));
    assert_eq!(s.as_bytes(), &reference);
}
