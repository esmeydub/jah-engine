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
fn basic() {
    outputs(
        r#"<?php $f=new Fiber(fn()=>42);$f->start();echo $f->getReturn();"#,
        b"42",
    );
}

#[test]
fn delayed() {
    outputs(
        r#"<?php $f=new Fiber(function(){echo 2;});echo 1;$f->start();echo 3;"#,
        b"123",
    );
}

#[test]
fn steps() {
    outputs(
        r#"<?php $f=new Fiber(function(){echo 1;Fiber::suspend();echo 3;Fiber::suspend();echo 5;});$f->start();echo 2;$f->resume();echo 4;$f->resume();"#,
        b"12345",
    );
}

#[test]
fn send() {
    outputs(
        r#"<?php $f=new Fiber(function(){$x=Fiber::suspend(1);return $x+2;});echo $f->start();$f->resume(5);echo $f->getReturn();"#,
        b"17",
    );
}

#[test]
fn saved() {
    outputs(
        r#"<?php $f=new Fiber(function(){$x=4;Fiber::suspend();return $x;});$f->start();$f->resume();echo $f->getReturn();"#,
        b"4",
    );
}

#[test]
fn status() {
    outputs(
        r#"<?php $f=new Fiber(fn()=>Fiber::suspend(1));echo (int)$f->isStarted();$f->start();echo (int)$f->isSuspended();$f->resume(4);echo (int)$f->isTerminated(),$f->getReturn();"#,
        b"0114",
    );
}

#[test]
fn caught() {
    outputs(
        r#"<?php $f=new Fiber(function(){try{Fiber::suspend(2);}catch(Exception $e){echo $e->getMessage();}return 9;});echo $f->start();$f->throw(new Exception("x"));echo $f->getReturn();"#,
        b"2x9",
    );
}

#[test]
fn running() {
    outputs(
        r#"<?php $f=new Fiber(function(){$x=Fiber::getCurrent();echo (int)$x->isRunning();});$f->start();"#,
        b"1",
    );
}

#[test]
fn relay() {
    outputs(
        r#"<?php $f=new Fiber(fn()=>Fiber::suspend(4));echo $f->start();$f->resume(8);echo $f->getReturn();"#,
        b"48",
    );
}

#[test]
fn failure() {
    outputs(
        r#"<?php $f=new Fiber(fn()=>throw new Exception("x"));try{$f->start();}catch(Exception $e){echo $e->getMessage();}echo (int)$f->isTerminated();"#,
        b"x1",
    );
}

#[test]
fn default_state() {
    outputs(
        r#"<?php $f=new Fiber(fn()=>null);echo (int)$f->isRunning(),(int)$f->isSuspended(),(int)$f->isTerminated();"#,
        b"000",
    );
}

#[test]
fn extra() {
    outputs(
        r#"<?php function sumargs(){$x=func_get_args();echo $x[0]+$x[1];}sumargs(4,3);"#,
        b"7",
    );
}

#[test]
fn count() {
    outputs(
        r#"<?php function n(){echo func_num_args();}n(1,2,3);"#,
        b"3",
    );
}
