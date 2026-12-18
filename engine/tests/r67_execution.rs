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
fn lexical() {
    outputs(
        r#"<?php class A{private $x;function __construct($x){$this->x=$x;}function f(){return function(){return $this->x;};}}$a=new A(3);$b=new A(9);$f=$a->f();echo $f();"#,
        b"3",
    );
}

#[test]
fn clone_alias() {
    outputs(
        r#"<?php $i=2;$f=function()use(&$i){return ++$i;};$g=clone $f;echo $g(),$f(),$i;"#,
        b"344",
    );
}

#[test]
fn clone_copy() {
    outputs(
        r#"<?php $i=2;$f=function()use($i){return $i;};$g=clone $f;$i=5;echo $g(),$f(),$i;"#,
        b"225",
    );
}

#[test]
fn clone_identity() {
    outputs(
        r#"<?php $f=function(){};$g=clone $f;echo (int)($f!==$g);"#,
        b"1",
    );
}

#[test]
fn invoke_array() {
    outputs(
        r#"<?php $f=function($i){return $i+3;};$c=[$f,"__invoke"];echo $c(6);"#,
        b"9",
    );
}

#[test]
fn forward() {
    outputs(
        r#"<?php $f=function($i){return $i+3;};$c="call_user_func";echo $c($f,6);"#,
        b"9",
    );
}

#[test]
fn foreach_empty() {
    outputs(
        r#"<?php $f=function(){};foreach($f as $x){echo 3;}echo 8;"#,
        b"8",
    );
}

#[test]
fn scope() {
    outputs(
        r#"<?php class A{function f(){return function(){return get_called_class();};}}$a=new A;$f=$a->f();echo $f();"#,
        b"A",
    );
}
