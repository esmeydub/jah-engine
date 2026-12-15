#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("R38 callback fixture must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("R38 callback fixture must execute");
        assert_eq!(actual.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn variable_function_dispatch_uses_name_value_at_call_time() {
    check(include_bytes!("../fixtures/r38/dynamic_functions.php"),
        include_bytes!("../fixtures/r38/dynamic_functions.expected"));
}

#[test]
fn call_user_func_forwards_source_function_arguments() {
    check(include_bytes!("../fixtures/r38/callback_forwarding.php"),
        include_bytes!("../fixtures/r38/callback_forwarding.expected"));
}

#[test]
fn nested_callbacks_use_distinct_snapshots_and_frame_scopes() {
    check(include_bytes!("../fixtures/r38/callback_nested.php"),
        include_bytes!("../fixtures/r38/callback_nested.expected"));
}

#[test]
fn unsupported_named_and_closure_domains_remain_closed() {
    for source in [
        b"<?php call_user_func();".as_slice(),
        b"<?php function f($x) { return $x; } call_user_func('f', x: 3);".as_slice(),
        b"<?php function f($x) { return $x; } call_user_func(callback: 'f', 3);".as_slice(),
        b"<?php function f($x) { return $x; } $fn='f'; $fn(x: 3);".as_slice(),
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
}

#[test]
fn invalid_callable_and_wrong_arity_are_rejected_without_crash() {
    for source in [
        b"<?php call_user_func(42);".as_slice(),
        b"<?php function f($a,$b) { return $a; } call_user_func('f', 1);".as_slice(),
        b"<?php $fn='not_defined'; $fn(1);".as_slice(),
    ] {
        let program=compile(source,DEFAULT_LIMITS).expect("valid syntax");
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            assert!(program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT,mode).is_err());
        }
    }
}
