#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile_with_php_diagnostics as compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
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
fn literal() {
    outputs(
        r#"<?php for($i=0;$i<2;$i++){foreach([1,2] as &$x){echo $x;}}"#,
        b"1212",
    );
}

#[test]
fn frame() {
    outputs(
        r#"<?php $a=range(1,1000);$s=0;foreach($a as &$v){$s+=$v;}echo $s;"#,
        b"500500",
    );
}

#[test]
fn insert() {
    outputs(
        r#"<?php $a=[1];foreach($a as &$v){echo $v;$a[1]=2;}"#,
        b"12",
    );
}

#[test]
fn update() {
    outputs(
        r#"<?php $a=[1,2];foreach($a as &$v){echo $v;$a[1]=4;}"#,
        b"14",
    );
}

#[test]
fn remove() {
    outputs(
        r#"<?php $a=[1,2,3];foreach($a as $k=>&$v){echo $v;unset($a[$k]);}echo count($a);"#,
        b"1230",
    );
}

#[test]
fn prior() {
    outputs(
        r#"<?php $a=[1,2,3];foreach($a as $k=>&$v){echo $v;unset($a[0]);}"#,
        b"123",
    );
}

#[test]
fn future() {
    outputs(
        r#"<?php $a=[1,2,3];foreach($a as $k=>&$v){echo $v;unset($a[1]);}"#,
        b"13",
    );
}

#[test]
fn append() {
    outputs(
        r#"<?php $a=[1];foreach($a as $k=>&$v){echo $k;unset($a[$k]);$a[]=7;if($k===4){break;}}"#,
        b"01234",
    );
}

#[test]
fn copy() {
    outputs(
        r#"<?php $b=[0,0];$a=[1,2];foreach($a as &$v){$b=$a;$v=5;break;}echo $b[0],$b[1];"#,
        b"52",
    );
}

#[test]
fn alias() {
    outputs(r#"<?php $a=[3];$a[1]=&$a[0];$a[0]=8;echo $a[1];"#, b"8");
}

#[test]
fn end_alias() {
    outputs(
        r#"<?php $a=[1,2];foreach($a as &$v){}$v=7;echo $a[1];"#,
        b"7",
    );
}

#[test]
fn sparse() {
    outputs(
        r#"<?php $a=[6=>2,9=>3];foreach($a as $k=>&$v){echo $k;unset($a[$k]);}"#,
        b"69",
    );
}

#[test]
fn mixed() {
    outputs(
        r#"<?php $a=["a"=>2,3=>2];foreach($a as $k=>&$v){echo $k;unset($a[$k]);}"#,
        b"a3",
    );
}

#[test]
fn skip() {
    outputs(
        r#"<?php $a=[1,2,3];foreach($a as $k=>&$v){unset($a[$k]);if($k===1){continue;}echo $v;}"#,
        b"13",
    );
}

#[test]
fn stop() {
    outputs(
        r#"<?php $a=[1,2];foreach($a as $k=>&$v){unset($a[$k]);break;}echo $a[1];"#,
        b"2",
    );
}

#[test]
fn step() {
    outputs(
        r#"<?php function g($n=2){for($i=1;$i<=5;$i+=$n){yield $i;}}foreach(g() as $x){echo $x;}"#,
        b"135",
    );
}

#[test]
fn explicit_step() {
    outputs(
        r#"<?php function g($n=2){for($i=1;$i<=5;$i+=$n){yield $i;}}foreach(g(3) as $x){echo $x;}"#,
        b"14",
    );
}

#[test]
fn values() {
    outputs(
        r#"<?php function g($a){foreach($a as $v){yield $v;}}foreach(g([2,3]) as $x){echo $x;}"#,
        b"23",
    );
}

#[test]
fn empty() {
    outputs(
        r#"<?php function g($a){foreach($a as $v){yield $v;}return 9;}$g=g([]);$g->rewind();echo $g->getReturn();"#,
        b"9",
    );
}

#[test]
fn keys() {
    outputs(
        r#"<?php function g($a){foreach($a as $k=>$v){yield $k=>$v;}}foreach(g([3=>5,6=>8]) as $k=>$x){echo $k,$x;}"#,
        b"3568",
    );
}

#[test]
fn suspend() {
    outputs(
        r#"<?php function f(...$x){echo 9;}function g(){f(a:1,b:yield);}$g=g();$g->rewind();echo 8;"#,
        b"8",
    );
}

#[test]
fn resume() {
    outputs(
        r#"<?php function f(...$x){echo $x["b"];}function g(){f(a:1,b:yield);}$g=g();$g->rewind();$g->send(6);"#,
        b"6",
    );
}

#[test]
fn gc() {
    outputs(
        r#"<?php function g($a){foreach($a as $v){yield $v;}}$g=g(range(1,5));$g->rewind();echo $g->current();$g->next();echo $g->current();"#,
        b"12",
    );
}
