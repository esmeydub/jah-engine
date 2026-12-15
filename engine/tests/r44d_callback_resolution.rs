#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect(source: &[u8], expected: &[u8]) {
    let module = compile(source, DEFAULT_LIMITS).expect("R44-D source must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = module
            .run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("R44-D source must execute");
        assert_eq!(output.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn static_callback_string_and_array_use_source_bodies() {
    expect(
        b"<?php class Compute { public static function double($x) { return $x * 2; } } echo call_user_func('Compute::double', 8); echo call_user_func(['Compute', 'double'], 9); echo call_user_func_array('Compute::double', [7]);",
        b"161814",
    );
}

#[test]
fn inherited_static_callback_resolves_declaring_body() {
    expect(
        b"<?php class BaseCall { public static function run($x) { return $x + 1; } } class ChildCall extends BaseCall {} echo call_user_func('ChildCall::run', 5); echo call_user_func_array(['ChildCall','run'], [8]);",
        b"69",
    );
}

#[test]
fn effective_static_override_uses_descendant_declaration() {
    expect(
        b"<?php class BaseCall { public static function run($x) { return $x + 1; } } class ChildCall extends BaseCall { public static function run($x) { return $x + 2; } } echo call_user_func('ChildCall::run', 5);",
        b"7",
    );
}

#[test]
fn instance_invoke_is_valid_class_metadata_and_callable() {
    expect(
        b"<?php class Invokable { public function __invoke($n) { return $n + 4; } } $x=new Invokable(); echo is_callable($x); echo $x(6);",
        b"110",
    );
}

#[test]
fn nonstatic_and_private_static_methods_are_not_public_static_callbacks() {
    for source in [
        b"<?php class Example { public function run($x) { return $x; } } echo call_user_func('Example::run', 3);".as_slice(),
        b"<?php class Example { private static function run($x) { return $x; } } echo call_user_func('Example::run', 3);".as_slice(),
    ] {
        let module = compile(source, DEFAULT_LIMITS).expect("class source must compile");
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            assert!(module.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).is_err(),
                "inaccessible or nonstatic callback executed: {mode:?}");
        }
    }
}
