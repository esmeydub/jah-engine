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
fn compound_method_value() {
    outputs("<?php class Box{function pack($v){return [$v];}}$b=new Box;$a=$b->pack($b);echo (int)($a[0]===$b);",b"1");
}
#[test]
fn enum_receiver() {
    outputs(
        "<?php enum E{case A;function label(){return $this->name;}}echo E::A->label();",
        b"A",
    );
}
#[test]
fn getter() {
    outputs(
        "<?php class A{public $x{get => 3;}}$a=new A;echo $a->x;",
        b"3",
    );
}
#[test]
fn suspended_table() {
    outputs(
        "<?php function g(){yield [8];}$it=g();$a=$it->current();echo $a[0];",
        b"8",
    );
}
#[test]
fn enum_bound() {
    let mut s = String::from("<?php enum E{");
    for n in 0..129 {
        s.push_str(&format!("case K{n};"))
    }
    s.push('}');
    assert!(compile(s.as_bytes(), DEFAULT_LIMITS).is_err());
}
