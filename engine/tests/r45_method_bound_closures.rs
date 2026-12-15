#![forbid(unsafe_code)]
//! Method receiver captures share the existing Closure identity graph.
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect_php(src: &[u8], expected: &[u8]) {
    let program = compile(src, DEFAULT_LIMITS).expect("R45 source must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("R45 source must execute");
        assert_eq!(output.as_slice(), expected, "mode={mode:?}");
    }
}

#[test]
fn anonymous_closure_bound_to_original_receiver_after_method_return() {
    expect_php(b"<?php class Box { public $v=40; public function make() { return function($x) { return $this->v+$x; }; } } $o=new Box(); $f=$o->make(); echo $f(2);", b"42");
}

#[test]
fn arrow_closure_bound_to_original_receiver_after_method_return() {
    expect_php(b"<?php class Box { public $v=40; public function make() { return fn($x)=>$this->v+$x; } } $o=new Box(); $f=$o->make(); echo $f(2);", b"42");
}

#[test]
fn bound_receiver_is_live_when_original_variable_is_unset() {
    expect_php(b"<?php class Box { public $v=42; public function make() { return fn()=>$this->v; } } $o=new Box(); $f=$o->make(); unset($o); echo $f();", b"42");
}

#[test]
fn arrow_carries_receiver_through_three_nested_closures() {
    expect_php(b"<?php class Box { public $v=42; public function make() { return fn()=>fn()=>fn()=>$this->v; } } $o=new Box(); $f=$o->make(); $g=$f(); $h=$g(); echo $h();", b"42");
}

#[test]
fn explicit_use_closure_in_a_method_captures_receiver_and_scalar() {
    expect_php(b"<?php class Box { public $v=40; public function make($x) { return function() use($x) { return $this->v+$x; }; } } $o=new Box(); $f=$o->make(2); echo $f();", b"42");
}

#[test]
fn method_returns_closure_through_an_outer_closure() {
    expect_php(b"<?php class Box { public $v=42; public function make() { return function() { return fn()=>$this->v; }; } } $o=new Box(); $f=$o->make(); $g=$f(); echo $g();", b"42");
}

#[test]
fn static_closures_inside_method_remain_receiverless() {
    expect_php(b"<?php class Box { public function make() { return static fn()=>42; } } $o=new Box(); $f=$o->make(); echo $f();", b"42");
}

#[test]
fn two_bound_closures_preserve_distinct_object_identities() {
    expect_php(b"<?php class Box { public $v=0; public function make() { return fn()=>$this->v; } } $a=new Box(); $a->v=11; $b=new Box(); $b->v=31; $fa=$a->make(); $fb=$b->make(); echo $fa()+$fb();", b"42");
}

#[test]
fn callable_dispatch_reuses_bound_receiver_and_heap_captures() {
    expect_php(b"<?php class Box { public $v=40; public function make() { return fn($x)=>$this->v+$x; } } $o=new Box(); $f=$o->make(); echo call_user_func($f,2);", b"42");
}

#[test]
fn static_closure_cannot_use_this_and_explicit_this_capture_is_invalid() {
    for src in [
        b"<?php class Box { public function make() { return static fn()=>$this->v; } }".as_slice(),
        b"<?php class Box { public function make() { return static function() { return $this->v; }; } }".as_slice(),
        b"<?php class Box { public function make() { return function() use($this) { return 1; }; } }".as_slice(),
        b"<?php class Box { public static function make() { return fn()=>$this->v; } }".as_slice(),
        b"<?php class Box { public function make() { return function() { $this=1; }; } }".as_slice(),
        b"<?php class Box { public function make() { return fn()=>($this=1); } }".as_slice(),
        b"<?php class Box { public function make() { return function() { unset($this); }; } }".as_slice(),
        b"<?php class Box { public function make() { return function() { $other=&$this; }; } }".as_slice(),
    ] {
        assert!(compile(src, DEFAULT_LIMITS).is_err(), "invalid receiver binding accepted: {src:?}");
    }
}
