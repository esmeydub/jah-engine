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
fn independent() {
    outputs(
        r#"<?php class A{public $x=1;}$a=new A;$b=clone $a;$b->x=2;echo $a->x,$b->x;"#,
        b"12",
    );
}
#[test]
fn std() {
    outputs(
        r#"<?php $a=new stdClass;$a->x=2;$b=clone $a;$b->x=3;echo $a->x,$b->x;"#,
        b"23",
    );
}
#[test]
fn callback() {
    outputs(
        r#"<?php class A{function __clone(){echo 'C';}}$a=new A;$b=clone $a;"#,
        b"C",
    );
}
#[test]
fn initial() {
    outputs(
        r#"<?php class A{public readonly int $x;function __construct(){ $this->x=4; }}$a=new A;echo $a->x;"#,
        b"4",
    );
}
#[test]
fn once() {
    outputs(
        r#"<?php class A{function __construct(public readonly int $x){} function __clone(){ $this->x=7; }}$a=new A(2);$b=clone $a;echo $a->x,$b->x;"#,
        b"27",
    );
}
#[test]
fn dynamic() {
    outputs(
        r#"<?php #[AllowDynamicProperties] class A{}$a=new A;$a->x=12;echo $a->x;"#,
        b"12",
    );
}
