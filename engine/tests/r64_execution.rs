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
fn logic() {
    outputs(
        r#"<?php try{throw new DomainException("d");}catch(RuntimeException $e){echo 0;}catch(LogicException $e){echo $e->getMessage();}"#,
        b"d",
    );
}

#[test]
fn runtime() {
    outputs(
        r#"<?php try{throw new OverflowException("o");}catch(RuntimeException $e){echo $e->getMessage();}"#,
        b"o",
    );
}

#[test]
fn counted() {
    outputs(
        r#"<?php try{throw new ArgumentCountError("a");}catch(TypeError $e){echo $e->getMessage();}"#,
        b"a",
    );
}

#[test]
fn parse() {
    outputs(
        r#"<?php try{throw new ParseError("p");}catch(CompileError $e){echo $e->getMessage();}"#,
        b"p",
    );
}

#[test]
fn severity() {
    outputs(
        r#"<?php $e=new ErrorException("m",42,7,"a",11);echo $e->getSeverity(),$e->getFile(),$e->getLine(),$e->getCode();"#,
        b"7a1142",
    );
}

#[test]
fn defaults() {
    outputs(
        r#"<?php $e=new ErrorException();echo $e->getSeverity(),$e->getCode();"#,
        b"10",
    );
}

#[test]
fn previous() {
    outputs(
        r#"<?php $a=new Exception("x");$e=new ErrorException("m",0,1,"a",5,$a);echo $e->getPrevious()===$a;"#,
        b"1",
    );
}

#[test]
fn named() {
    outputs(
        r#"<?php $e=new ErrorException(severity:9,message:"x");echo $e->getMessage(),$e->getSeverity();"#,
        b"x9",
    );
}

#[test]
fn iterator() {
    outputs(
        r#"<?php function g(){yield from new ArrayIterator([4=>2,7=>5]);}foreach(g() as $k=>$v){echo $k,$v;}"#,
        b"4275",
    );
}

#[test]
fn key() {
    outputs(
        r#"<?php function g($k){yield $k=>3;}$g=g(6);echo $g->key(),$g->current();"#,
        b"63",
    );
}

#[test]
fn arguments() {
    outputs(
        r#"<?php function g(){yield func_get_args();}$g=g(7,9);$a=$g->current();echo $a[0],$a[1];"#,
        b"79",
    );
}

#[test]
fn reflection() {
    outputs(
        r#"<?php try{throw new ReflectionException("r");}catch(Exception $e){echo $e->getMessage();}"#,
        b"r",
    );
}
