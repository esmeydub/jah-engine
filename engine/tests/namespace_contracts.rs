#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error, ThrowableClass},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(actual, expected, "{mode:?}");
    }
}
fn missing_constant(source: &[u8], name: &str) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    let expected = format!("\nFatal error: Uncaught Error: Undefined constant \"{name}\" in /r34-legacy.php:1\nStack trace:\n#0 {{main}}\n  thrown in /r34-legacy.php on line 1\n");
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/r34-legacy.php", true);
        assert!(matches!(outcome.result, Err(Error::UncaughtThrown(ThrowableClass::Error))), "{mode:?}");
        assert!(outcome.output.is_empty(), "{mode:?}");
        assert_eq!(fatal.as_deref(), Some(expected.as_bytes()), "{mode:?}");
    }
}
macro_rules! fixture {
    ($test:ident, $name:literal) => {
        #[test]
        fn $test() {
            check(include_bytes!(concat!("../fixtures/r24/", $name, ".php")),
                  include_bytes!(concat!("../fixtures/r24/", $name, ".expected")));
        }
    };
}
fixture!(function_shadowing_and_explicit_global_calls, "functions");
fixture!(forward_calls_and_repeated_short_names, "scopes");
fixture!(class_and_function_import_tables, "imports");
fixture!(class_identity_inheritance_and_method_resolution, "classes");
fixture!(qualified_return_contracts, "return_types");
fixture!(exception_names_do_not_fall_back_to_global_classes, "catch");
fixture!(class_literals_and_default_values, "literals");
fixture!(imports_reset_on_reopening_namespace, "reopened");
fixture!(unqualified_function_and_constant_fallback, "fallback");
fixture!(different_namespaces_have_distinct_class_tags, "class_identity");
fixture!(original_source_line_positions_survive_lowering, "source_positions");
fixture!(dynamic_static_dispatch_uses_qualified_metadata, "dynamic_static");

#[test]
fn case_insensitive_resolution_does_not_rewrite_argument_labels() {
    check(br"<?php namespace CaseTest;
        function Add($left,$right=2) { return $left+$right; }
        echo aDD(right: 8, left: 3), '|', \casetest\ADD(4), '|', __NAMESPACE__;", b"11|6|CaseTest");
}

#[test]
fn malformed_namespace_boundaries_do_not_merge_statements() {
    for source in [
        b"<?php echo 1; namespace A; echo 2;".as_slice(),
        b"<?php namespace A; namespace B {}",
        b"<?php namespace A {} echo 1;",
        b"<?php namespace A { echo 1 } namespace B { ; }",
        b"<?php namespace A { namespace B; }",
        b"<?php namespace A; if (true) use X\\Y; echo 1;",
        b"<?php namespace A; function f(){ use X\\Y; }",
        b"<?php namespace A; use X\\Y as Alias; use X\\Z as Alias;",
        b"<?php namespace A; use X\\{Y,,Z};",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
    // R34 accepts this valid import; its absent target fails at the read.
    missing_constant(b"<?php namespace A; use const X\\Y; echo Y;", "X\\Y");
}

#[test]
fn unavailable_dynamic_and_qualified_operations_remain_explicit() {
    for source in [
        b"<?php namespace N; \\N\\strlen('abc');".as_slice(),
        b"<?php namespace N; new stdClass;",
        b"<?php namespace N; echo self::class;",
        b"<?php namespace N; $o=new \\stdClass; echo $o::class;",
        b"<?php namespace N; class C {} class c {}",
        b"<?php namespace N; use X\\Y as C; class C {}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
    // A qualified relative constant has no fallback to a global builtin.
    missing_constant(b"<?php namespace N; echo N\\PHP_INT_SIZE;", "N\\N\\PHP_INT_SIZE");
}

#[test]
fn namespace_and_import_budgets_are_finite() {
    let mut source = String::from("<?php namespace ");
    source.push_str(&"a".repeat(129));
    source.push_str("; echo 1;");
    assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
    let mut source = String::from("<?php namespace N;");
    for index in 0..257 { source.push_str(&format!("use Other\\A{index};")); }
    assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
    let mut source = String::from("<?php ");
    for index in 0..257 { source.push_str(&format!("namespace N{index} {{}}")); }
    assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
}
