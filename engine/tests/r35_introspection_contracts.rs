#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

#[test]
fn class_interface_and_function_presence_in_both_modes() {
    let php = include_bytes!("../fixtures/r35/declared_functions_classes.php");
    let expected = include_bytes!("../fixtures/r35/declared_functions_classes.expected");
    let program = compile(php, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, stdout) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(&stdout, expected, "{mode:?}");
    }
}

#[test]
fn metadata_lookup_is_read_only_and_supports_named_arguments() {
    let php = br#"<?php
        interface Api {}
        class A implements Api {}
        function run(int $x = 1) { return $x; }
        var_dump(class_exists(autoload: false, class: 'A'));
        var_dump(interface_exists(interface: 'Api', autoload: false));
        var_dump(function_exists(function: 'run'));
        var_dump(class_exists(class: 'missing', autoload: false));
        var_dump(is_iterable([]), is_countable([]));
    "#;
    let program = compile(php, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, stdout) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(&stdout, b"bool(true)\nbool(true)\nbool(true)\nbool(false)\nbool(true)\nbool(true)\n", "{mode:?}");
    }
}

#[test]
fn reserved_named_labels_keep_case_and_do_not_mask_declarations() {
    let php = b"<?php interface Api {} class A implements Api {} function fn_test() {} var_dump(class_exists(class: 'A'), interface_exists(interface: 'Api'), function_exists(function: 'fn_test'));";
    let program = compile(php, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, stdout) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(&stdout, b"bool(true)\nbool(true)\nbool(true)\n");
    }
    assert!(compile(b"<?php class A {} var_dump(class_exists(Class: 'A'));", DEFAULT_LIMITS).is_err());
}

#[test]
fn source_rejects_incorrect_presence_arity_and_unknown_labels() {
    for code in [
        b"<?php class_exists();".as_slice(),
        b"<?php class_exists('A', false, true);",
        b"<?php class_exists(unknown: 'A');",
        b"<?php interface_exists();",
        b"<?php function_exists('a', 'b');",
        b"<?php function_exists(x: 'f');",
        b"<?php function FUNCTION_EXISTS($name) {}",
    ] {
        assert!(compile(code, DEFAULT_LIMITS).is_err(), "{code:?}");
    }
}
