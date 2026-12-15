#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect(source: &[u8], output: &[u8]) {
    let module = compile(source, DEFAULT_LIMITS).expect("Closure source must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, actual) = module.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("Closure bytecode must execute");
        assert_eq!(actual.as_slice(), output, "{mode:?}");
    }
}

#[test]
fn anonymous_function_is_a_callable_object() {
    expect(b"<?php $f = function($n) { return $n + 1; }; echo $f(41); echo get_class($f);", b"42Closure");
}

#[test]
fn lexical_capture_is_reinitialized_from_the_original_snapshot_each_call() {
    expect(b"<?php $n=3; $f=function($x) use($n) { $n=$n+1; return $n+$x; }; $n=100; echo $f(2); echo $f(2); echo $n;", b"66100");
}

#[test]
fn independent_closures_do_not_alias_environments() {
    expect(b"<?php function make($n) { return function($x) use($n) { $n=$n+1; return $n+$x; }; } $a=make(1); $b=make(10); echo $a(1); echo $a(1); echo $b(1);", b"3312");
}

#[test]
fn closure_dispatch_supports_call_user_func_array() {
    expect(b"<?php $inc=function($n) { return $n + 1; }; echo call_user_func_array($inc, [41]);", b"42");
}

#[test]
fn unimplemented_reference_capture_and_parameter_alias_fail_closed() {
    for src in [
        b"<?php $f=function() use(&$unbound) { return $unbound; };".as_slice(),
        b"<?php $f=function(&$n) { return $n; };".as_slice(),
    ] {
        assert!(compile(src, DEFAULT_LIMITS).is_err(), "unexpected implicit Closure semantics: {src:?}");
    }
}

// R45 opens method-local closure creation; keep the former rejection as a
// positive regression contract instead of removing its source coverage.
#[test]
fn method_local_closure_can_be_created_and_invoked() {
    expect(b"<?php class A { function f() { $f=function(){return 1;}; return $f(); } } $a=new A(); echo $a->f();", b"1");
}
