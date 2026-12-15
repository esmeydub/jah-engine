#![forbid(unsafe_code)]
use php_rust_engine::{ByteString, DataError, PackedValues, PhpArray, Value};

#[test]
fn fast_and_growth_paths_preserve_values_and_limit() {
    for initial in [0, 1, 7, 33] {
        let mut v = PackedValues::with_capacity(initial, 33).unwrap();
        for i in 0..33 {
            v.push(Value::Int(i)).unwrap();
            assert_eq!(v.len(), (i + 1) as usize);
        }
        assert!(matches!(v.push(Value::Int(99)), Err((DataError::LimitExceeded, Value::Int(99)))));
        for (i, x) in v.as_slice().iter().enumerate() {
            assert!(matches!(x, Value::Int(n) if *n == i as i64));
        }
        let capacity = v.capacity();
        v.clear();
        v.push(Value::Null).unwrap();
        assert_eq!(v.capacity(), capacity);
    }
    let mut empty = PackedValues::new(0);
    assert!(matches!(empty.push(Value::Null), Err((DataError::LimitExceeded, Value::Null))));
}

#[test]
fn rejected_dynamic_values_return_ownership_and_sharing() {
    let mut v = PackedValues::with_capacity(1, 1).unwrap();
    let original = ByteString::from_bytes(b"abc", 8).unwrap();
    v.push(Value::Bytes(original.share())).unwrap();
    let mut returned = match v.push(Value::Bytes(original.share())) {
        Err((DataError::LimitExceeded, Value::Bytes(s))) => s,
        other => panic!("unexpected {other:?}"),
    };
    assert!(returned.shares_storage(&original));
    returned.set_byte(0, b'z').unwrap();
    assert_eq!(original.as_bytes(), b"abc");
    assert_eq!(returned.as_bytes(), b"zbc");
    let mut a = PhpArray::new(2);
    a.append(Value::Int(7)).unwrap();
    let result = v.push(Value::Array(a.share()));
    match result {
        Err((DataError::LimitExceeded, Value::Array(b))) => assert!(a.shares_storage(&b)),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(v.len(), 1);
}
