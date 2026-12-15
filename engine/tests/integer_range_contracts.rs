#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
    ArrayKey, Value,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

fn output(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, expected);
    }
}

#[test]
fn integer_range_orders_values_and_evaluates_named_arguments_in_source_order() {
    output(
        br#"<?php
            function operand($n) { echo $n; return $n; }
            $a = range(step: operand(2), end: operand(6), start: operand(1));
            $b = range(6, 1, -2);
            $c = range(4, 4);
            $d = range(PHP_INT_MIN + 2, PHP_INT_MIN);
            $e = range(PHP_INT_MAX - 2, PHP_INT_MAX, step: 2);
            echo "|", count($a), ":", $a[0], $a[1], $a[2], "|", $b[0], $b[1], $b[2],
                 "|", $c[0], "|", $d[2], "|", $e[1];
        "#,
        b"261|3:135|642|4|-9223372036854775808|9223372036854775807",
    );
}

#[test]
fn bad_steps_raise_value_error_without_replacing_the_destination() {
    output(
        br#"<?php
            $a = range(9, 9);
            try { $a = range(1, 7, 0); } catch (ValueError $e) { echo $e->getMessage(), "\n"; }
            try { $a = range(1, 3, -1); } catch (ValueError $e) { echo $e->getMessage(), "\n"; }
            try { $a = range(7, 1, 8); } catch (Error $e) { echo $e->getMessage(), "\n"; }
            echo $a[0];
        "#,
        b"range(): Argument #3 ($step) cannot be 0\nrange(): Argument #3 ($step) must be greater than 0 for increasing ranges\nrange(): Argument #3 ($step) must be less than the range spanned by argument #1 ($start) and argument #2 ($end)\n9",
    );
}

#[test]
fn range_creates_packed_storage_and_preserves_automatic_keys_across_cow() {
    let program = compile(
        b"<?php $a = range(1, 260); $b = $a; $a[0] = 900; $b[] = 17; echo $a[0]; return $b;",
        DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        let (result, stdout) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        let Value::Array(array) = result else { panic!("expected array"); };
        assert_eq!(stdout, b"900");
        assert_eq!(array.len(), 261);
        assert!(array.is_packed());
        assert_eq!(array.segment_count(), if mode == ArrayMode::Segmented { Some(2) } else { None });
        assert!(matches!(array.get(&ArrayKey::int(0)), Some(Value::Int(1))));
        assert!(matches!(array.get(&ArrayKey::int(260)), Some(Value::Int(17))));
        assert!(!array.has_identity_edges());
    }
}

#[test]
fn range_checks_capacity_and_cumulative_bulk_work() {
    let wide = compile(b"<?php return range(PHP_INT_MIN, PHP_INT_MAX);", DEFAULT_LIMITS).unwrap();
    let two_ranges = compile(b"<?php $a = range(1, 60); return range(1, 60);", DEFAULT_LIMITS).unwrap();
    let limited = php_rust_engine::execution::Limits { steps: 100, ..DEFAULT_LIMITS };
    for mode in MODES {
        assert_eq!(
            wide.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(),
            Error::ResourceLimit,
        );
        assert_eq!(
            two_ranges.run_with_array_mode(limited, OUTPUT_LIMIT, mode).unwrap_err(),
            Error::ResourceLimit,
        );
    }
}

#[test]
fn freshly_built_range_can_enter_the_existing_closed_reference_loop() {
    output(
        b"<?php $a = range(1, 3); foreach ($a as &$x) { $x++; } unset($x); echo $a[0], $a[1], $a[2];",
        b"234",
    );
}
