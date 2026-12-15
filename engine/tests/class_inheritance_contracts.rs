#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn inherited_constructor_dispatch_and_aliases_survive_gc() {
    let program = compile(include_bytes!("../fixtures/class_inheritance.php"), DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, bytes) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(bytes, b"8|8|22|12|22\nroot|mid|leaf:mid\n14|missing\n6\n100|root\n");
    }
}

#[test]
fn unrelated_receiver_still_fails_before_argument_evaluation() {
    let program = compile(
        b"<?php
        class Base { public function take($n) { return $n; } }
        class Derived extends Base {}
        class Other {}
        function side() { echo 'arg'; return 1; }
        $x = new Other; echo 'before|'; $x->take(side());",
        DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        let actual = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert_eq!(actual.result.unwrap_err(), Error::UnsupportedOperands);
        assert_eq!(actual.output, b"before|");
    }
}

#[test]
fn property_layout_preserves_ancestor_order_and_independent_defaults() {
    let source = b"<?php
        class A { public $a = 0; public $text = 'abc'; }
        class B extends A { public $b = 0; public $text = 'xyz'; }
        $left = new B;
        $right = new B;
        $left->b = 100;
        $right->a = 1;
        var_dump($left < $right);
        $alias =& $left->text;
        $alias[0] = 'Q';
        echo $left->text, '|', $right->text;";
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, bytes) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(bytes, b"bool(true)\nQyz|xyz");
    }
}

#[test]
fn unsupported_ancestry_and_excess_effective_layout_are_rejected() {
    for source in [
        b"<?php class A extends A {}".as_slice(),
        b"<?php class A extends B {} class B extends A {}",
        b"<?php class A extends Exception {}",
        b"<?php class A {public function test($x){}} class B extends A {public static function test($x){}}",
        b"<?php class A {public function test($x){}} class B extends A {public function test($x,$y){}}",
        b"<?php class A {public $x;} class B extends A {public $x; public $x;}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
    let mut source = String::from("<?php class A {");
    for index in 0..64 { source.push_str(&format!("public $p{index};")); }
    source.push_str("} class B extends A {public $overflow;}");
    let error = compile(source.as_bytes(), DEFAULT_LIMITS).unwrap_err();
    assert_eq!(error.message, "class property capacity");
}
