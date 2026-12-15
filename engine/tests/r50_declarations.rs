#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile_source_with_diagnostics as compile, DEFAULT_LIMITS},
    execution::ArrayMode,
    ini::Settings,
};

fn fatal(source: &str, message: &str) {
    let error = compile(source.as_bytes(), DEFAULT_LIMITS).unwrap_err();
    let declaration = error.declaration.expect(source);
    assert!(!declaration.parse);
    assert_eq!(declaration.message.as_bytes(), message.as_bytes());
}
#[test]
fn static_dispatch() {
    fatal(
        "<?php interface Box {function __CALLStatic($key,$values);}",
        "Method Box::__CALLStatic() must be static",
    );
    fatal(
        "<?php class Box {static function __invoke() {}}",
        "Method Box::__invoke() cannot be static",
    );
}
#[test]
fn arity_before_static() {
    fatal(
        "<?php class X {static function __sleep($x) {}}",
        "Method X::__sleep() cannot take arguments",
    );
    fatal(
        "<?php class X {function __get(...$args) {}}",
        "Method X::__get() must take exactly 1 argument",
    );
}
#[test]
fn reference_before_type() {
    fatal(
        "<?php class X {function __call(int &$n,$args) {}}",
        "Method X::__call() cannot take arguments by reference",
    );
}
#[test]
fn typed_arguments() {
    fatal(
        "<?php class X {function __call(string|int $n, int $xs) {}}",
        "X::__call(): Parameter #2 ($xs) must be of type array when declared",
    );
}
#[test]
fn typed_result() {
    fatal(
        "<?php class X {function __isset($n): ?bool {}}",
        "X::__isset(): Return type must be bool when declared",
    );
    fatal(
        "<?php class X {function __construct(): void {}}",
        "Method X::__construct() cannot declare a return type",
    );
}
#[test]
fn legal_signatures_do_not_enable_unimplemented_dispatch() {
    for method in [
        "__get(?string $n)",
        "__call(mixed $n, iterable $args)",
        "__debugInfo():array",
        "__isset($n):true",
        "__clone():never",
    ] {
        let s = format!("<?php class X {{ function {method} {{}} }}");
        let e = compile(s.as_bytes(), DEFAULT_LIMITS).unwrap_err();
        assert_eq!(e.message, "magic method unsupported", "{method}");
        assert!(e.declaration.is_none());
    }
}
#[test]
fn reserved_leaf() {
    fatal(
        "<?php namespace X; class INT {}",
        "Cannot use \"INT\" as a class name as it is reserved",
    );
    fatal(
        "<?php interface bool {}",
        "Cannot use \"bool\" as an interface name as it is reserved",
    );
}
#[test]
fn ordered_and_bounded() {
    let program = compile(b"<?php echo 7;\r\nclass _ {}", DEFAULT_LIMITS).unwrap();
    let msg =
        b"\nDeprecated: Using \"_\" as a class name is deprecated since 8.4 in t.php on line 2\n";
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let run = |limit, settings| {
            program
                .run_with_settings(DEFAULT_LIMITS, limit, mode, b"t.php", true, Some(settings))
                .0
        };
        let settings = Settings::displayed();
        let small = run(msg.len() - 1, settings);
        assert!(small.result.is_err() && small.output.is_empty());
        let exact = run(msg.len() + 1, settings);
        assert!(exact.result.is_ok());
        assert_eq!(exact.output, [msg.as_slice(), b"7"].concat());
        for option in ["display_errors=0", "error_reporting=1"] {
            let mut hidden = settings;
            hidden.apply(option).unwrap();
            assert_eq!(run(1, hidden).output, b"7");
        }
    }
}
