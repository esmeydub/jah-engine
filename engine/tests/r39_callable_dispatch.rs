#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect_bytes(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("R39 source must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("R39 source must execute");
        assert_eq!(output.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn string_static_array_method_and_invokable_object_share_call_frames() {
    expect_bytes(include_bytes!("../fixtures/r39/callback_forms.php"),
                 include_bytes!("../fixtures/r39/callback_forms.expected"));
}

#[test]
fn forwarding_an_ordered_array_is_bounded_and_preserves_arguments() {
    expect_bytes(include_bytes!("../fixtures/r39/argument_array.php"),
                 include_bytes!("../fixtures/r39/argument_array.expected"));
}

#[test]
fn nested_callbacks_do_not_reuse_another_frames_registers() {
    expect_bytes(include_bytes!("../fixtures/r39/nested_callbacks.php"),
                 include_bytes!("../fixtures/r39/nested_callbacks.expected"));
}

#[test]
fn invalid_dynamic_targets_and_reference_forwarding_remain_closed() {
    for script in [
        b"<?php function id($x) { return $x; } call_user_func_array('id', ['unknown' => 3]);".as_slice(),
        b"<?php function id($x) { return $x; } call_user_func_array('id', []);".as_slice(),
        b"<?php function id($x) { return $x; } call_user_func_array('id', 2);".as_slice(),
        b"<?php function ref(&$x) { return $x; } call_user_func_array('ref', [1]);".as_slice(),
        b"<?php $cb = [2, 'missing']; $cb();".as_slice(),
    ] {
        let program = compile(script, DEFAULT_LIMITS).expect("input must parse");
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            assert!(program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).is_err(),
                    "unexpected callback success: {script:?}, {mode:?}");
        }
    }
}

#[test]
fn non_public_or_static_invoke_does_not_create_callable_objects() {
    for script in [
        b"<?php class C { private function __invoke() {} }".as_slice(),
        b"<?php class C { public static function __invoke() {} }".as_slice(),
    ] {
        assert!(compile(script, DEFAULT_LIMITS).is_err());
    }
}
