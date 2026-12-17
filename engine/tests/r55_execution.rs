#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
fn outputs(s: &str, expected: &[u8]) {
    let program = compile(s.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, bytes) = program
            .run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .unwrap();
        assert_eq!(bytes, expected, "{mode:?}");
    }
}
#[test]
fn nested_diamond() {
    outputs("<?php trait A{function f(){echo __TRAIT__;}}trait B{use A;}trait C{use A;}class D{use B,C;} $o=new D;$o->f();",b"A")
}
#[test]
fn abstract_contract() {
    outputs("<?php trait A{abstract function f();} class C{use A;function f(){echo 4;}} $o=new C;$o->f();",b"4")
}
#[test]
fn shared_property() {
    outputs("<?php trait A{public $n=1;}trait B{public $n=1;}class C{use A,B;} $o=new C;$o->n=9;echo $o->n;",b"9")
}
#[test]
fn independent_loops() {
    outputs("<?php function g($n){for($i=0;$i<$n;$i++){yield $i;}}$a=g(3);$b=g(0);echo $a->current();$a->next();echo $a->current();var_dump($b->valid());$a->next();echo $a->key();",b"01bool(false)\n2")
}
#[test]
fn magic_presence() {
    outputs("<?php class C{function __isset($k){echo $k;return true;}function __unset($k){echo $k;}}$c=new C;var_dump(isset($c->v));unset($c->z);",b"vbool(true)\nz")
}
#[test]
fn invalid_composition() {
    for s in [
        "<?php trait A{use B;}trait B{use A;}class C{use A;}",
        "<?php trait A{abstract function f($x);}class C{use A;function f(){}}",
    ] {
        assert!(compile(s.as_bytes(), DEFAULT_LIMITS).is_err());
    }
}
#[test]
fn global_in_method() {
    outputs(
        "<?php class C{function bump(){global $v;$v+=2;}}$v=3;$o=new C;$o->bump();echo $v;",
        b"5",
    )
}
#[test]
fn literal_global_in_function() {
    outputs(
        "<?php function bump(){$GLOBALS['v']+=2;}$v=7;bump();echo $v;",
        b"9",
    )
}
#[test]
fn canonical_case_bytes() {
    outputs(
        "<?php enum Size:string{case Small='s';}echo serialize(Size::Small);",
        b"E:10:\"Size:Small\";",
    );
}
#[test]
fn receiver_root() {
    outputs("<?php class C{function __unset($k){global $obj;$obj=null;var_dump($this);}}$obj=new C;unset($obj->x);var_dump($obj);",b"object(C)#1 (0) {\n}\nNULL\n");
}
#[test]
fn final_import_contract() {
    outputs("<?php trait T{function f(){echo 9;}}class A{use T{f as final;}}class B extends A{}$o=new B;$o->f();",b"9");
    assert!(compile(b"<?php trait T{function f(){}}class A{use T{f as final;}}class B extends A{function f(){}}",DEFAULT_LIMITS).is_err());
}
