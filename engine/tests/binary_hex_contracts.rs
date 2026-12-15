#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error, Limits},
    DataError,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn binary_hex_encodes_bytes_and_preserves_copy_on_write() {
    let program = compile(
        br#"<?php
          $source = "\0\xffAb";
          $copy = $source;
          $hex = BIN2HEX(string: $source,);
          $source[0] = "Z";
          echo $hex, "|", bin2hex($copy), "|", bin2hex($source), "|", bin2hex("");
          echo "|", bin2hex(-13), "|", bin2hex(true), "|", bin2hex(false);
        "#,
        DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"00ff4162|00ff4162|5aff4162||2d3133|31|");
    }
}

#[test]
fn binary_hex_enforces_arity_and_parameter_name() {
    for source in [
        br#"<?php bin2hex();"#.as_slice(),
        br#"<?php bin2hex("a", "b");"#,
        br#"<?php bin2hex(other: "a");"#,
        br#"<?php function BIN2HEX($string) {}"#,
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
}

#[test]
fn binary_hex_checks_length_and_accumulated_work() {
    let short_limit = Limits { string_bytes: 5, ..DEFAULT_LIMITS };
    let oversized = compile(b"<?php return bin2hex('abc');", short_limit).unwrap();
    let repeated = compile(
        br#"<?php
          $source = "x";
          for ($i = 0; $i < 15; ++$i) { $source = $source . $source; }
          for ($i = 0; $i < 700; ++$i) { $hex = bin2hex($source); }
        "#,
        DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        assert_eq!(
            oversized.run_with_array_mode(short_limit, OUTPUT_LIMIT, mode).unwrap_err(),
            Error::Data(DataError::LimitExceeded),
        );
        assert_eq!(
            repeated.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(),
            Error::ResourceLimit,
        );
    }
}
