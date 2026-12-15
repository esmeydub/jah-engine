#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
    DataError,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn bytes_empty_and_named_argument_order() {
    let source = br#"<?php
        function count_arg() { echo "n"; return 2; }
        function bytes_arg() { echo "s"; return "a\0\xff"; }
        echo str_repeat(times: count_arg(), string: bytes_arg());
        echo strlen(str_repeat("", PHP_INT_MAX)), strlen(str_repeat("bytes", 0));
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"nsa\x00\xffa\x00\xff00");
    }
}

#[test]
fn negative_count_is_catchable_and_preserves_the_destination() {
    let source = br#"<?php
        $out = "kept";
        try { $out = str_repeat("", -1); }
        catch (ValueError $e) { echo $e->getMessage(), "\n"; }
        echo $out;
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"str_repeat(): Argument #2 ($times) must be greater than or equal to 0\nkept");
    }
}

#[test]
fn reservation_and_cumulative_work_limits() {
    let limits = php_rust_engine::execution::Limits { string_bytes: 12, ..DEFAULT_LIMITS };
    let fits = compile(b"<?php echo str_repeat('abc', 4);", limits).unwrap();
    let exceeds = compile(b"<?php return str_repeat('abc', 5);", limits).unwrap();
    let overflow = compile(b"<?php return str_repeat('abc', PHP_INT_MAX);", DEFAULT_LIMITS).unwrap();
    let cumulative = compile(
        b"<?php for ($i = 0; $i < 65; ++$i) { $x = str_repeat('a', 1048576); }",
        DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        assert_eq!(fits.run_with_array_mode(limits, OUTPUT_LIMIT, mode).unwrap().1, b"abcabcabcabc");
        assert_eq!(exceeds.run_with_array_mode(limits, OUTPUT_LIMIT, mode).unwrap_err(), Error::Data(DataError::LimitExceeded));
        assert_eq!(overflow.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(), Error::ResourceLimit);
        assert_eq!(cumulative.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(), Error::ResourceLimit);
    }
}

#[test]
fn validates_arity_and_keeps_coercion_outside_this_contract() {
    for src in [
        b"<?php return str_repeat('abc');".as_slice(),
        b"<?php return str_repeat('abc', 1, 2);",
        b"<?php return str_repeat(string: 'abc', count: 1);",
        b"<?php function str_repeat($a, $b) { return $a; }",
    ] {
        assert!(compile(src, DEFAULT_LIMITS).is_err());
    }
    let program = compile(b"<?php return str_repeat('abc', '2');", DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        assert_eq!(program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(), Error::UnsupportedOperands);
    }
}
