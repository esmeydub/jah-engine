#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT, SOURCE_LIMIT}, execution::ArrayMode, Value};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, expected, "{mode:?}");
    }
}
macro_rules! fixture {
    ($name:ident, $file:literal) => {
        #[test] fn $name() {
            check(include_bytes!(concat!("../fixtures/r27/", $file, ".php")),
                  include_bytes!(concat!("../fixtures/r27/", $file, ".expected")));
        }
    };
}
fixture!(plain_and_double_quoted_labels, "plain");
fixture!(nowdoc_preserves_all_bytes, "nowdoc");
fixture!(heredoc_escapes_are_not_double_quote_escapes, "escapes");
fixture!(space_indent_and_blank_lines, "indent_spaces");
fixture!(tab_indent_and_blank_lines, "indent_tabs");
fixture!(empty_documents, "empty");
fixture!(supported_interpolation, "interpolation");
fixture!(delimiters_expression_and_inline_text, "delimiters");
fixture!(constant_defaults_and_class_properties, "defaults");
fixture!(crlf_preserved, "crlf");
fixture!(cr_preserved, "cr");
fixture!(binary_prefix_and_bytes, "binary");
fixture!(trailing_backslash_is_literal, "final_slash");
fixture!(namespace_and_source_lines_preserved, "namespace_lines");

#[test]
fn malformed_documents_and_extended_interpolation_reject() {
    for source in [
        b"<?php echo <<<E\nno closing;".as_slice(),
        b"<?php echo <<<E \na\nE;",
        b"<?php echo <<<\"E'\na\nE;",
        b"<?php echo <<<9E\na\n9E;",
        b"<?php echo <<<E\n a\n  E;",
        b"<?php echo <<<E\n  a\n \tE;",
        b"<?php echo <<<E\n  a\n\t\n  E;",
        b"<?php echo <<<E\n$x->p\nE;",
        b"<?php echo <<<E\n{$a[0]}\nE;",
        b"<?php echo <<<E\n${x}\nE;",
        b"<?php function f($x=<<<E\n$y\nE){}",
        b"<?php echo <<<E\n\\u{}\nE;",
    ] { assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}"); }
}

#[test]
fn string_and_source_limits_are_enforced() {
    let mut limits = DEFAULT_LIMITS;
    limits.string_bytes = 2;
    let p = compile(b"<?php return <<<E\n  ab\n  E;", limits).unwrap();
    for mode in MODES {
        let (v, _) = p.run_with_array_mode(limits, OUTPUT_LIMIT, mode).unwrap();
        let Value::Bytes(b) = v else { panic!("expected bytes"); };
        assert_eq!(b.as_bytes(), b"ab");
    }
    assert!(compile(b"<?php return <<<'E'\nabc\nE;", limits).is_err());
    let huge = format!("<?php echo <<<E\n{}\nE;", "x".repeat(SOURCE_LIMIT));
    assert!(compile(huge.as_bytes(), DEFAULT_LIMITS).is_err());
}

#[test]
fn interpolation_part_and_output_limits() {
    let many = format!("<?php $x=1; return <<<E\n{}\nE;", "$x".repeat(33));
    assert!(compile(many.as_bytes(), DEFAULT_LIMITS).is_err());
    let p = compile(b"<?php echo <<<E\n  abc\n  E;", DEFAULT_LIMITS).unwrap();
    for mode in MODES { assert!(p.run_with_array_mode(DEFAULT_LIMITS, 2, mode).is_err()); }
}

#[test]
fn unchanged_quoted_strings_and_shift_operator() {
    check(br#"<?php $x=2; echo "\"$x",'\n',1<<3;"#, b"\"2\\n8");
}
