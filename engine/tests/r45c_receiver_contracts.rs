#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("R45-C source must compile");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("R45-C source must execute");
        assert_eq!(actual.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn captured_receiver_observes_later_property_mutation() {
    expect(b"<?php class Box { public $v=1; public function make() { return fn()=>$this->v; } } $o=new Box(); $f=$o->make(); $o->v=42; echo $f();", b"42");
}

#[test]
fn named_array_dispatch_preserves_receiver_and_parameter_slots() {
    expect(b"<?php class Box { public $v=40; public function make() { return fn($x)=>$this->v+$x; } } $o=new Box(); $f=$o->make(); echo call_user_func_array($f,['x'=>2]);", b"42");
}

#[test]
fn captured_receiver_survives_heap_pressure_after_creator_exits() {
    expect(b"<?php class Box { public $v=42; public function make() { return fn()=>$this->v; } } $o=new Box(); $f=$o->make(); unset($o); $i=0; while($i<9000){$tmp=new Box(); ++$i;} unset($tmp); echo $f();", b"42");
}

#[test]
fn receiver_binding_cannot_be_replaced_indirectly() {
    for source in [
        b"<?php class Box { public function make() { return function(){list($this)=[1];}; } }".as_slice(),
        b"<?php class Box { public function make() { return function(){foreach([1] as $this){} }; } }".as_slice(),
        b"<?php class Box { public function make() { return function(){try{} catch(Exception $this){} }; } }".as_slice(),
        b"<?php class Box { public function make() { return function(){return function() use(&$this){};}; } }".as_slice(),
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "receiver write accepted: {source:?}");
    }
}

#[test]
fn method_local_reference_capture_remains_outside_this_revision() {
    let source = b"<?php class Box { public function make($x) { return function() use(&$x){return $x;}; } }";
    assert!(compile(source, DEFAULT_LIMITS).is_err());
}
