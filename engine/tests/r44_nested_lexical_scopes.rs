#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect_php(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("nested closure must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("nested closure must execute");
        assert_eq!(output.as_slice(), expected, "mode={mode:?}");
    }
}

#[test]
fn nested_arrow_creates_an_executable_closure() {
    expect_php(b"<?php $f=fn()=>fn()=>42; $g=$f(); echo $g();", b"42");
}

#[test]
fn transitive_capture_from_grandparent_frame() {
    expect_php(b"<?php $x=7; $f=fn($y)=>fn($z)=>$x+$y+$z; $g=$f(5); echo $g(30);", b"42");
}

#[test]
fn transitive_capture_across_three_nested_arrow_frames() {
    expect_php(b"<?php $x=42; $f=fn()=>fn()=>fn()=>$x; $g=$f(); $h=$g(); echo $h();", b"42");
}

#[test]
fn parameters_shadow_their_ancestors_at_each_level() {
    expect_php(b"<?php $x=100; $f=fn($x)=>fn($x)=>$x+1; $g=$f(4); echo $g(41); echo $x;", b"42100");
}

#[test]
fn transitive_capture_takes_a_snapshot_at_arrow_creation() {
    expect_php(b"<?php $x=5; $f=fn()=>fn()=>$x; $g=$f(); $x=99; echo $g();", b"5");
}

#[test]
fn arrow_can_return_an_explicit_use_closure() {
    expect_php(b"<?php $x=6; $f=fn($y)=>function($z) use($x,$y){return $x+$y+$z;}; $g=$f(9); echo $g(27);", b"42");
}

#[test]
fn arrow_to_explicit_use_ref_is_an_isolated_cell() {
    expect_php(b"<?php $x=3; $f=fn()=>function() use(&$x){++$x; return $x;}; $g=$f(); echo $g(); echo $g(); echo $x;", b"453");
}

#[test]
fn regular_closure_can_return_an_arrow_with_lexical_capture() {
    expect_php(b"<?php $x=12; $f=function($n) use($x){return fn($z)=>$x+$n+$z;}; $g=$f(10); echo $g(20);", b"42");
}

#[test]
fn anonymous_function_inside_arrow_without_use_is_independent() {
    expect_php(b"<?php $f=fn()=>function(){return 42;}; $g=$f(); echo $g();", b"42");
}

#[test]
fn unknown_lexical_captures_continue_to_fail_closed() {
    for src in [
        b"<?php $f=fn()=>fn()=>$missing;".as_slice(),
        b"<?php $f=fn()=>function() use($missing){return $missing;};".as_slice(),
        b"<?php class T { public function f() { return static fn()=>fn()=>$this; } }".as_slice(),
    ] {
        assert!(compile(src, DEFAULT_LIMITS).is_err(), "unsupported source accepted: {src:?}");
    }
}
