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
fn inherited() {
    outputs(
        r#"<?php class A{static function f(){echo get_called_class();}}class B extends A{}B::f();"#,
        b"B",
    );
}

#[test]
fn receiver() {
    outputs(
        r#"<?php class A{function f(){echo get_called_class();}}class B extends A{}$b=new B;$b->f();"#,
        b"B",
    );
}

#[test]
fn override_method() {
    outputs(
        r#"<?php class A{function f(){echo 1;}}class B extends A{#[Override] function f(){echo 2;}}$b=new B;$b->f();"#,
        b"2",
    );
}

#[test]
fn contract() {
    outputs(
        r#"<?php interface I{function f();}class B implements I{#[Override] function f(){echo 4;}}$b=new B;$b->f();"#,
        b"4",
    );
}

#[test]
fn arg() {
    outputs(
        r#"<?php function f($x){$x=5;echo func_get_arg(0);}f(1);"#,
        b"5",
    );
}

#[test]
fn nargs() {
    outputs(
        r#"<?php function f($x,$y=3){echo func_num_args();}f(1);f(2,3);"#,
        b"12",
    );
}

#[test]
fn unused() {
    outputs(r#"<?php #[Deprecated] function f(){echo 7;}echo 8;"#, b"8");
}

#[test]
fn explicit_class() {
    outputs(
        r#"<?php class A{function f(){echo get_class($this);}} class B extends A{} $b=new B;$b->f();"#,
        b"B",
    );
}
