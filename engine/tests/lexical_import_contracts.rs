#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{ArrayMode, Error, ThrowableClass}};

fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(actual, expected, "{mode:?}");
    }
}
macro_rules! fixture {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            check(include_bytes!(concat!("../fixtures/r25/", $file, ".php")),
                  include_bytes!(concat!("../fixtures/r25/", $file, ".expected")));
        }
    };
}
fixture!(grouped_classes_and_trailing_comma, "group_classes");
fixture!(grouped_functions_and_named_arguments, "group_functions");
fixture!(mixed_import_kinds_are_disjoint, "group_mixed");
fixture!(grouped_nested_prefix_and_alias, "group_prefix");
fixture!(builtin_constant_aliases_and_defaults, "builtin_constant_imports");
fixture!(constant_function_and_parameter_names_are_disjoint, "constant_function_names");
fixture!(magic_function_names_and_defaults, "magic_functions");
fixture!(method_names_follow_declaring_class, "magic_methods");
fixture!(scoped_class_literals_and_property_defaults, "scoped_literals");
fixture!(magic_names_survive_nested_blocks_and_ternary, "magic_branches");
fixture!(imports_reset_in_reopened_namespace, "reopened_imports");
fixture!(global_lexical_magic_names, "magic_global");

#[test]
fn constant_imports_preserve_case_and_missing_target_errors() {
    for (source, name) in [
        (br"<?php namespace N; use const Missing\C; echo C;".as_slice(), "Missing\\C"),
        (br"<?php namespace N; use const PHP_INT_SIZE as Size; echo size;", "N\\size"),
        (br"<?php namespace N; use const X\{Y}; echo Y;", "X\\Y"),
    ] {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        let expected = format!("\nFatal error: Uncaught Error: Undefined constant \"{name}\" in /r34-legacy.php:1\nStack trace:\n#0 {{main}}\n  thrown in /r34-legacy.php on line 1\n");
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/r34-legacy.php", true);
            assert!(matches!(outcome.result, Err(Error::UncaughtThrown(ThrowableClass::Error))), "{mode:?}");
            assert!(outcome.output.is_empty(), "{mode:?}");
            assert_eq!(fatal.as_deref(), Some(expected.as_bytes()), "{mode:?}");
        }
    }
    check(br"<?php namespace N; const X=4; echo X;", b"4");
    assert!(compile(br"<?php namespace N; class C { const X=3; } echo C::X;", DEFAULT_LIMITS).is_err());
}
#[test]
fn malformed_groups_and_duplicate_aliases_reject() {
    for source in [
        br"<?php namespace N; use A\{};".as_slice(),
        br"<?php namespace N; use A\{B,,C};",
        br"<?php namespace N; use A\{B as Z,C as z};",
        br"<?php namespace N; use function A\{function B};",
        br"<?php namespace N; use A\{\B};",
        br"<?php namespace N; use A\{B}; use D\B;",
        br"<?php namespace N; use const PHP_INT_SIZE as X, PHP_INT_MIN as X;",
        br"<?php namespace N; function f(){ use A\{B}; }",
    ] { assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}"); }
}
#[test]
fn unsupported_scoped_literals_do_not_fabricate_names() {
    for source in [
        br"<?php echo self::class;".as_slice(),
        br"<?php class C {public function f(){return parent::class;}}",
        br"<?php class C {public function f(){return static::class;}}",
        br"<?php class C {} echo self::class;",
    ] { assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}"); }
}
#[test]
fn grouped_imports_obey_total_count_and_name_limits() {
    let mut source = String::from("<?php namespace N; use A\\{");
    for i in 0..257 { source.push_str(&format!("B{i},")); }
    source.push_str("};");
    assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
    let source = format!("<?php namespace N; use {}\\{{B}};", "A".repeat(128));
    assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
}
