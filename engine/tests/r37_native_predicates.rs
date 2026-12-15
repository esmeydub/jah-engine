#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("native predicate fixture must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, stdout) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("native predicate fixture must execute");
        assert_eq!(stdout.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn binary_array_predicates_preserve_key_spelling_and_order() {
    check(include_bytes!("../fixtures/r37/array_predicates.php"),
          include_bytes!("../fixtures/r37/array_predicates.expected"));
}

#[test]
fn property_predicates_read_declared_and_dynamic_fields_without_mutation() {
    check(include_bytes!("../fixtures/r37/property_predicates.php"),
          include_bytes!("../fixtures/r37/property_predicates.expected"));
}

#[test]
fn string_predicates_use_binary_bytes_and_php_empty_needle_rules() {
    check(include_bytes!("../fixtures/r37/string_predicates.php"),
          include_bytes!("../fixtures/r37/string_predicates.expected"));
}

#[test]
fn numeric_and_byte_predicates_follow_php_integer_wrap() {
    check(include_bytes!("../fixtures/r37/numeric_byte_predicates.php"),
          include_bytes!("../fixtures/r37/numeric_byte_predicates.expected"));
}

#[test]
fn named_parameters_and_arity_remain_closed() {
    for invalid in [
        b"<?php array_is_list();".as_slice(),
        b"<?php array_key_exists('x');".as_slice(),
        b"<?php property_exists('C', 'x', 'extra');".as_slice(),
        b"<?php str_starts_with('text');".as_slice(),
        b"<?php str_contains(wrong: 'x', needle: 'y');".as_slice(),
        b"<?php chr(wrong: 65);".as_slice(),
        b"<?php ord(codepoint: 65);".as_slice(),
        b"<?php is_finite(value: 3);".as_slice(),
    ] {
        assert!(compile(invalid, DEFAULT_LIMITS).is_err(), "{invalid:?}");
    }
}

#[test]
fn array_named_label_does_not_break_legacy_array_constructor_or_case() {
    // `array:` labels are case-sensitive, but the keyword still starts
    // `array(...)` literals. PHP 8.4 accepts both in the same expression.
    check(
        b"<?php var_dump(array_is_list(array: array(1, 2))); var_dump(array_key_exists(key: 1, array: array(0 => 9, 1 => 11)));",
        b"bool(true)\nbool(true)\n",
    );
    for invalid in [
        b"<?php array_is_list(Array: [1, 2]);".as_slice(),
        b"<?php array_key_exists(key: 1, Array: [0 => 9, 1 => 11]);".as_slice(),
    ] {
        assert!(compile(invalid, DEFAULT_LIMITS).is_err(), "{invalid:?}");
    }
}
