use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
    ArrayKey, DataError, PhpArray, Value,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn failed_array_appends_leave_flat_nested_and_property_values_intact() {
    let source = br#"<?php
        function rhs() { echo "rhs|"; return 9; }
        class Box { public $value; }
        $a = [PHP_INT_MAX => 1];
        $copy = $a;
        $tree = [$a];
        $box = new Box;
        $box->value = $a;
        try { $a[] = rhs(); }
        catch (Error $e) { echo $e->getMessage(), "|"; }
        try { $tree[0][] = 2; }
        catch (Error) { echo "nested|"; }
        try { $box->value[] = 3; }
        catch (Error) { echo "property|"; }
        finally { echo "finally|"; }
        $stored = $box->value;
        $child = $tree[0];
        echo $a[PHP_INT_MAX], $copy[PHP_INT_MAX], $stored[PHP_INT_MAX], $child[PHP_INT_MAX], "|";
        unset($a[PHP_INT_MAX]);
        $a[] = 4;
        echo $a[PHP_INT_MAX], $copy[PHP_INT_MAX];
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(
            DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true,
        );
        assert!(outcome.result.is_ok());
        assert!(fatal.is_none());
        assert_eq!(
            outcome.output,
            b"rhs|Cannot add element to the array as the next element is already occupied|nested|property|finally|1111|41",
        );
    }
}

#[test]
fn uncaught_append_uses_the_append_site_and_error_class() {
    let program = compile(b"<?php\n$a = [PHP_INT_MAX => 1];\necho 'before';\n$a[] = 2;\n", DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(
            DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true,
        );
        assert_eq!(outcome.result.unwrap_err(), Error::Data(DataError::IndexOccupied));
        assert_eq!(outcome.output, b"before");
        assert_eq!(
            fatal.unwrap(),
            b"\nFatal error: Uncaught Error: Cannot add element to the array as the next element is already occupied in /fixture.php:4\nStack trace:\n#0 {main}\n  thrown in /fixture.php on line 4\n",
        );
    }
}

#[test]
fn automatic_keys_survive_holes_descending_writes_limits_and_copy_on_write() {
    for mode in MODES {
        let mut array = match mode {
            ArrayMode::Contiguous => PhpArray::new(8),
            ArrayMode::Segmented => PhpArray::new_segmented(8),
        };
        assert_eq!(array.append(Value::Int(10)).unwrap(), 0);
        assert_eq!(array.append(Value::Int(11)).unwrap(), 1);
        assert_eq!(array.append(Value::Int(12)).unwrap(), 2);
        array.remove(&ArrayKey::int(1)).unwrap();
        array.set(ArrayKey::int(-2), Value::Int(20)).unwrap();
        array.set(ArrayKey::int(-4), Value::Int(40)).unwrap();
        assert!(!array.is_packed());
        assert_eq!(array.append(Value::Int(13)).unwrap(), 3);
        array.set(ArrayKey::int(i64::MAX), Value::Int(99)).unwrap();
        let shared = array.share();
        assert!(matches!(
            array.append(Value::Int(14)),
            Err((DataError::IndexOccupied, Value::Int(14)))
        ));
        assert!(array.shares_storage(&shared));
        array.remove(&ArrayKey::int(i64::MAX)).unwrap();
        assert_eq!(array.append(Value::Int(14)).unwrap(), i64::MAX);
        assert!(matches!(array.get(&ArrayKey::int(i64::MAX)), Some(Value::Int(14))));
        assert!(matches!(shared.get(&ArrayKey::int(i64::MAX)), Some(Value::Int(99))));
    }
}
