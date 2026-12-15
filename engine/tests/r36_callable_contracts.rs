#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

#[test]
fn linked_callable_introspection_matches_php_in_both_array_modes() {
    let php = include_bytes!("../fixtures/r36/callable_presence.php");
    let expected = include_bytes!("../fixtures/r36/callable_presence.expected");
    let program = compile(php, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn callable_is_read_only_and_named_arguments_obey_parameter_contract() {
    let source = b"<?php function yes() {} var_dump(is_callable(value: 'yes')); var_dump(is_callable(value: 'nope'));";
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"bool(true)\nbool(false)\n", "{mode:?}");
    }
    for bad in [
        b"<?php is_callable();".as_slice(),
        b"<?php is_callable('x', false);".as_slice(),
        b"<?php is_callable(bad: 'x');".as_slice(),
    ] { assert!(compile(bad, DEFAULT_LIMITS).is_err()); }
}

#[test]
fn method_declaration_presence_includes_inherited_private_and_does_not_call() {
    let php = include_bytes!("../fixtures/r36/method_presence.php");
    let expected = include_bytes!("../fixtures/r36/method_presence.expected");
    let program = compile(php, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn method_exists_named_arguments_and_arity() {
    let source = b"<?php class D { function test() {} } var_dump(method_exists(method: 'test', object_or_class: 'D'));";
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"bool(true)\n", "{mode:?}");
    }
    for bad in [
        b"<?php method_exists('X');".as_slice(),
        b"<?php method_exists('X', 'y', 'z');".as_slice(),
        b"<?php method_exists(bad: 'X', method: 'y');".as_slice(),
    ] { assert!(compile(bad, DEFAULT_LIMITS).is_err()); }
}
