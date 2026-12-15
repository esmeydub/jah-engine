#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn matches_php(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("arrow must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("arrow must execute");
        assert_eq!(output.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn anonymous_arrow_is_executable_and_uses_params() {
    matches_php(b"<?php $f=fn($x)=>$x*2; echo $f(21); echo get_class($f);", b"42Closure");
}

#[test]
fn implicit_capture_is_snapshot_at_creation() {
    matches_php(b"<?php $v=3; $f=fn($x)=>$x+$v; $v=100; echo $f(2); echo $f(2); echo $v;", b"55100");
}

#[test]
fn arrow_capture_does_not_persist_local_mutations() {
    matches_php(b"<?php $n=2; $f=fn()=>$n++; echo $f(); echo $f(); echo $n;", b"222");
}

#[test]
fn shadowing_parameters_prevents_capture() {
    matches_php(b"<?php $x=99; $f=fn($x)=>$x+1; echo $f(4); echo $x;", b"599");
}

#[test]
fn arrow_outlives_creator_frame() {
    matches_php(b"<?php function make($n) { return fn($x)=>$n+$x; } $f=make(10); echo $f(32);", b"42");
}

#[test]
fn captures_are_preserved_as_array_reads() {
    matches_php(b"<?php $v=[3,4]; $f=fn($i)=>$v[$i]; $v=[10,20]; echo $f(0); echo $f(1);", b"34");
}

#[test]
fn arrow_is_callable_through_array_dispatch() {
    matches_php(b"<?php $v=10; $f=fn($x)=>$v+$x; echo is_callable($f); echo call_user_func_array($f,[32]);", b"142");
}

#[test]
fn static_arrow_and_static_anonymous_closures_use_existing_runtime() {
    matches_php(b"<?php $v=4; $a=static fn($x)=>$x+$v; $b=static function($x) use($v) { return $x+$v; }; echo $a(3); echo $b(3);", b"77");
}

#[test]
fn unsupported_arrow_forms_fail_closed() {
    for src in [
        b"<?php $f=fn()=>$unknown;".as_slice(),
        b"<?php $f=fn(&$x)=>$x;".as_slice(),
        b"<?php $f=fn(...$args,$late)=>$args;".as_slice(),
        b"<?php class C { public static function f() { return fn()=>$this; } }".as_slice(),
    ] {
        assert!(compile(src, DEFAULT_LIMITS).is_err(), "unsupported arrow accepted: {src:?}");
    }
}
