#![forbid(unsafe_code)]
use php_rust_engine::compiler::{compile, compile_source_with_diagnostics, DEFAULT_LIMITS};

fn diagnostic(source: &str, parse: bool, text: &str) {
    assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
    let e = compile_source_with_diagnostics(source.as_bytes(), DEFAULT_LIMITS).unwrap_err();
    let diagnostic = e.declaration.unwrap();
    assert_eq!(diagnostic.parse, parse);
    assert_eq!(diagnostic.message.as_bytes(), text.as_bytes());
}
#[test]
fn enum_contracts() {
    diagnostic(
        "<?php enum Choice {case A = 9;}",
        false,
        "Case A of non-backed enum Choice must not have a value",
    );
    diagnostic(
        "<?php enum Choice:int {case B;}",
        false,
        "Case B of backed enum Choice must have a value",
    );
}
#[test]
fn labels() {
    diagnostic(
        "<?php goto missing;",
        false,
        "'goto' to undefined label 'missing'",
    );
    diagnostic(
        "<?php goto inner; while(true){inner: break;}",
        false,
        "'goto' into loop or switch statement is disallowed",
    );
}
#[test]
fn reserved_tokens() {
    diagnostic(
        "<?php const die = 9;",
        true,
        "syntax error, unexpected token \"exit\", expecting identifier",
    );
    diagnostic(
        "<?php 9__3;",
        true,
        "syntax error, unexpected identifier \"__3\"",
    );
}
#[test]
fn visibility_and_references() {
    diagnostic(
        "<?php $GLOBALS = 4;",
        false,
        "$GLOBALS can only be modified using the $GLOBALS[$name] = $value syntax",
    );
    diagnostic(
        "<?php $v = &$obj?->p;",
        false,
        "Cannot take reference of a nullsafe chain",
    );
}
#[test]
fn balanced_fallback() {
    for s in [
        "<?php enum Valid {case A;}",
        "<?php trait X {function f(){}} class Y{use X;}",
        "<?php goto done; done: echo 2;",
    ] {
        // R53 links these complete modules. They must execute successfully.
        let program = compile_source_with_diagnostics(s.as_bytes(), DEFAULT_LIMITS).unwrap();
        let (_, output) = program.run(DEFAULT_LIMITS, 1024).unwrap();
        assert_eq!(
            output,
            if s.contains("echo") {
                b"2".as_slice()
            } else {
                b""
            }
        );
    }
    for s in [
        "<?php enum X { case A = 1; ",
        "<?php trait T {} class A {use Missing;}",
    ] {
        assert!(
            compile_source_with_diagnostics(s.as_bytes(), DEFAULT_LIMITS)
                .unwrap_err()
                .declaration
                .is_none(),
            "{s}"
        );
    }
}
#[test]
fn bounded_recovery() {
    for s in [
        format!("<?php {}goto end;", " ".repeat(32768)),
        format!("<?php {}goto end;", ";".repeat(1025)),
    ] {
        assert!(
            compile_source_with_diagnostics(s.as_bytes(), DEFAULT_LIMITS)
                .unwrap_err()
                .declaration
                .is_none()
        );
    }
}

#[test]
fn recovery_respects_valid_contexts() {
    // The normal frontend may reject an unsupported feature without claiming a PHP error.
    for source in [
        "<?php function take(&$dest) {} take($values[]);",
        "<?php class A {public private(set) int $x;} unknown();",
        "<?php function gen() { yield from []; }",
        "<?php function gen() { yield [] => 2; }",
        "<?php function f(){yield 1;} array_slice(length: 1, array: [], offset: 0);",
        "<?php trait Worker {abstract function run();} class A {use Worker; #[Override] function run(){}}",
        "<?php class C {const CASE = 9;} unknown();",
        "<?php ; namespace Test; unknown();",
    ] {
        if let Err(e)=compile_source_with_diagnostics(source.as_bytes(),DEFAULT_LIMITS){
            assert!(e.declaration.is_none(),"{source}: {e:?}");
        }
    }
}

#[test]
fn property_dimension_is_not_a_call_argument() {
    diagnostic(
        "<?php class X {public $items = [][];}",
        false,
        "Cannot use [] for reading",
    );
}
#[test]
fn first_interpolation_and_literal_locations() {
    for (body, active) in [("$name", false), ("{$name}", false), ("hi $name", true)] {
        let source = format!("<?php\n echo <<<MSG\n{body}\n  MSG;\n");
        let e = compile_source_with_diagnostics(source.as_bytes(), DEFAULT_LIMITS).unwrap_err();
        assert_eq!(e.declaration.unwrap().active_file, active);
    }
}
