#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn comparison_borrows_binary_values_and_preserves_owners() {
    let source = br#"<?php
        $a = ["a\0\xff"];
        $b = $a;
        echo strcmp($a[0], "a\0\x01"), "|", strncmp($a[0], "a\0\x01", 2), "|";
        echo strcasecmp("\xffAx", "\xffaY"), "|", strcasecmp("\xffAZ", "\xffaz"), "|";
        echo strncmp("x", "xy", 1), "|", strncmp("x", "xy", PHP_INT_MAX), "|";
        $b[0][0] = "B";
        echo $a[0], $b[0];
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        assert_eq!(
            program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap().1,
            b"254|0|-1|0|0|-1|a\0\xffB\0\xff"
        );
    }
}

#[test]
fn negative_length_preserves_destination_and_finally() {
    let source = br#"<?php
        $dest = 7;
        try {
            try { $dest = strncasecmp("", "", -1); }
            finally { echo "F|"; }
        } catch (ValueError $e) { echo $e->getMessage(), "|"; }
        echo $dest;
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        assert_eq!(
            program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap().1,
            b"F|strncasecmp(): Argument #3 ($length) must be greater than or equal to 0|7"
        );
    }
}

#[test]
fn prefix_bounds_only_charge_the_relevant_bytes() {
    let prefix = compile(
        b"<?php $x = str_repeat('a', 1048576); for ($i = 0; $i < 34; ++$i) { $r = strncmp($x, $x, 1); } return $r;",
        DEFAULT_LIMITS,
    ).unwrap();
    let full = compile(
        b"<?php $x = str_repeat('a', 1048576); for ($i = 0; $i < 34; ++$i) { $r = strcmp($x, $x); } return $r;",
        DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        assert!(prefix.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).is_ok());
        assert_eq!(full.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(), Error::ResourceLimit);
    }
}

#[test]
fn unsupported_arguments_and_builtin_redefinitions_remain_explicit() {
    for source in [
        b"<?php echo strncmp('a', 'b');".as_slice(),
        b"<?php echo strcmp('a', 'b', 1);",
        b"<?php echo strcasecmp(first: 'a', string2: 'b');",
        b"<?php function STRNCASECMP($a, $b, $c) {}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
}
