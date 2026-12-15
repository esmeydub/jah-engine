#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect(source: &[u8], expected: &[u8]) {
    let module = compile(source, DEFAULT_LIMITS).expect("supported reference Closure syntax");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, actual) = module.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("reference Closure should run");
        assert_eq!(actual.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn reference_capture_updates_outer_variable() {
    expect(b"<?php $n=10; $f=function() use(&$n) { $n=$n+5; return $n; }; echo $f(); echo $n;", b"1515");
}

#[test]
fn reference_capture_survives_creator_frame_exit() {
    expect(b"<?php function make($n) { return function() use(&$n) { $n=$n+1; return $n; }; } $f=make(3); echo $f(); echo $f();", b"45");
}

#[test]
fn two_closures_share_a_single_lexical_cell() {
    expect(b"<?php $n=2; $a=function() use(&$n){$n=$n+3;}; $b=function() use(&$n){return $n;}; $a(); echo $b(); echo $n;", b"55");
}

#[test]
fn by_value_and_by_reference_captures_remain_independent() {
    expect(b"<?php $n=1; $a=function() use($n) { $n=$n+1; return $n; }; $b=function() use(&$n) { $n=$n+10; return $n; }; echo $a(); echo $b(); echo $a(); echo $n;", b"211211");
}

#[test]
fn call_user_func_array_keeps_reference_capture_live() {
    expect(b"<?php $n=8; $f=function($delta) use(&$n) {$n=$n+$delta; return $n;}; echo call_user_func_array($f,[2]); echo $n;", b"1010");
}

#[test]
fn reference_closure_is_callable_as_an_object() {
    expect(b"<?php $n=4; $f=function() use(&$n) { return $n; }; echo is_callable($f);", b"1");
}

#[test]
fn ordinary_invokable_object_is_callable() {
    expect(b"<?php class Invoker { public function __invoke() { return 5; } } $o=new Invoker(); echo is_callable($o);", b"1");
}

#[test]
fn unsupported_reference_parameter_and_static_receiver_scope_remain_closed() {
    for source in [
        b"<?php $f=function(&$n) { return $n; };".as_slice(),
        b"<?php class C { function f() { return static function() { return $this; }; } }".as_slice(),
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
}
