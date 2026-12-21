#![forbid(unsafe_code)]
use php_rust_engine::{
    execution::{units, ArrayMode},
    ini::Settings,
};
fn outputs(s: &str, expected: &[u8]) {
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let path = std::env::current_dir().unwrap().join("case.php");
        let out = units::run(s.as_bytes().to_vec(), path, mode, Settings::displayed()).unwrap();
        assert_eq!(out, expected);
    }
}

#[test]
fn import_scopes() {
    outputs(
        r#"<?php namespace A; class X{static function v(){return 'a';}} function f(){return 1;} namespace B; class Z{static function v(){return 'b';}} function h(){return 2;} namespace C;use A\X as Y;use function A\f as r;function eachA(){yield Y::v();yield r();} namespace D; use B\Z as Y;use function B\h as r;function eachB(){yield Y::v();yield r();}foreach(\C\eachA() as $v)echo $v;foreach(eachB() as $v)echo $v;foreach(\C\eachA() as $v)echo $v;"#,
        b"a1b2a1",
    );
}

#[test]
fn case_and_operators() {
    outputs(
        r#"<?php trait Ops{function match($x){yield $x !== null && $x >= 3 ? $x + 1 : 0;}} class X{use Ops;} $x=new X();echo $x?->match(3)->current(),$x->match(null)->current();"#,
        b"40",
    );
}

#[test]
fn repeated_trait() {
    outputs(
        r#"<?php trait T{function g($n){yield $n;yield $n+1;}}class A{use T;} $a=new A();$b=$a->g(4);$c=$a->g(8);echo $b->current(),$c->current();$b->next();echo $b->current(),$c->current();"#,
        b"4858",
    );
}

#[test]
fn hook_yields() {
    outputs(
        r#"<?php class P{public $x=3 {get{yield 1;yield $this->x;}}}$p=new P();foreach($p->x as $v){echo $v;}foreach($p->x as $v){echo $v;}"#,
        b"1313",
    );
}

#[test]
fn literal_bytes() {
    outputs(
        r#"<?php function g(){yield 'value';yield 1_000; yield 'longer name';}foreach(g() as $v){echo $v;} ?>inline<?php foreach(g() as $v){echo $v;}"#,
        b"value1000longer nameinlinevalue1000longer name",
    );
}

#[test]
fn nested_function() {
    outputs(
        r#"<?php function outer(){return function($v){yield $v;};} $g=outer(); echo $g(1)->current(),outer()(2)->current();"#,
        b"12",
    );
}

#[test]
fn reflection_reuse() {
    outputs(
        r#"<?php $g=function(){yield 1;}; $r=new ReflectionFunction($g);echo (int)$r->isGenerator(),$g()->current(),(int)$r->isGenerator();"#,
        b"111",
    );
}

#[test]
fn static_local() {
    outputs(
        r#"<?php function countup(){static $n=0; $n++;yield $n;} echo countup()->current(),countup()->current();"#,
        b"12",
    );
}

#[test]
fn unpack_values() {
    outputs(
        r#"<?php function readargs(...$a){yield from $a;}foreach(readargs(...[1,3,5]) as $v){echo $v;}"#,
        b"135",
    );
}

#[test]
fn mixed_spacing() {
    outputs(
        r#"<?php FuNcTiOn    words($v){  /* skip */ yield $v; } echo words(4)->current();"#,
        b"4",
    );
}
