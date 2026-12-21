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
fn send_call() {
    outputs(
        r#"<?php function g(){echoValue(yield 7); }function echoValue($n){echo $n;} $g=g();echo $g->current();$g->send(9);"#,
        b"79",
    );
}

#[test]
fn send_method() {
    outputs(
        r#"<?php class C{function f($n){echo $n;}} function g($c){$c->f(yield);} $g=g(new C());$g->send(5);"#,
        b"5",
    );
}

#[test]
fn send_nested() {
    outputs(
        r#"<?php function e($v){echo $v;return $v+1;} function g(){e(e(yield));} $g=g();$g->send(5);"#,
        b"56",
    );
}

#[test]
fn send_key() {
    outputs(
        r#"<?php function g(){yield false=>2;yield null=>3;yield 5;}foreach(g() as $k=>$v){echo $k,$v;}"#,
        b"2305",
    );
}

#[test]
fn send_surplus() {
    outputs(
        r#"<?php function g(){yield 4;} $g=g(range(1,3));echo $g->current();"#,
        b"4",
    );
}

#[test]
fn send_closure() {
    outputs(
        r#"<?php function g(){$f=function($x){echo $x;};$f(yield);} $g=g();$g->send(5);"#,
        b"5",
    );
}

#[test]
fn send_receiver() {
    outputs(
        r#"<?php class C{function g(){yield $this;}}$c=new C();$g=$c->g();echo (int)($g->current()===$c);"#,
        b"1",
    );
}

#[test]
fn send_capture() {
    outputs(
        r#"<?php class C{function f(){return function(){yield $this;};}}$c=new C();$f=$c->f();$g=$f();echo (int)($g->current()===$c);"#,
        b"1",
    );
}

#[test]
fn send_arrow() {
    outputs(
        r#"<?php $f=fn()=>yield 8;$g=$f();echo $g->current();$g->send(3);echo $g->getReturn();"#,
        b"83",
    );
}

#[test]
fn send_bound_arrow() {
    outputs(
        r#"<?php $a=3;$f=fn($x)=>yield $x+$a;$a=5;$g=$f(1);echo $g->current();"#,
        b"4",
    );
}

#[test]
fn send_delegate_arrow() {
    outputs(
        r#"<?php $f=fn()=>yield from [4,5];foreach($f() as $v){echo $v;}"#,
        b"45",
    );
}

#[test]
fn next_value() {
    outputs(
        r#"<?php $a=[4,5];echo next($a),key($a),current($a),prev($a);"#,
        b"5154",
    );
}

#[test]
fn end_value() {
    outputs(
        r#"<?php $a=['a'=>1,'b'=>2];echo end($a),key($a),reset($a),key($a);"#,
        b"2b1a",
    );
}

#[test]
fn empty_cursor() {
    outputs(
        r#"<?php $a=[];echo (int)(next($a)===false),(int)(key($a)===null),(int)(reset($a)===false);"#,
        b"111",
    );
}

#[test]
fn after_end() {
    outputs(
        r#"<?php $a=[7,8];end($a);next($a);echo (int)(current($a)===false),(int)(prev($a)===false),reset($a);"#,
        b"117",
    );
}

#[test]
fn cursor_copy() {
    outputs(
        r#"<?php $a=[3,4,5];next($a);$b=$a;next($b);echo current($a),current($b);"#,
        b"45",
    );
}

#[test]
fn cursor_alias() {
    outputs(r#"<?php $a=[1,2];$b=&$a;next($b);echo current($a);"#, b"2");
}

#[test]
fn cursor_delete() {
    outputs(
        r#"<?php $a=[1,2,3];next($a);unset($a[0]);echo current($a);unset($a[1]);echo current($a);"#,
        b"23",
    );
}

#[test]
fn cursor_inner() {
    outputs(r#"<?php $a=[[3,4]];next($a[0]);echo current($a[0]);"#, b"4");
}

#[test]
fn cursor_append() {
    outputs(r#"<?php $a=[1];next($a);$a[]=2;echo current($a);"#, b"2");
}

#[test]
fn gc_option() {
    outputs(
        r#"<?php echo ini_set('zend.enable_gc','0'),(int)gc_enabled(),ini_set('zend.enable_gc','1'),(int)gc_enabled();"#,
        b"1001",
    );
}

#[test]
fn gc_repeat() {
    outputs(
        r#"<?php gc_disable();echo ini_set('zend.enable_gc',0),ini_get('zend.enable_gc');gc_enable();echo ini_get('zend.enable_gc');"#,
        b"001",
    );
}

#[test]
fn magic_new() {
    outputs(
        r#"<?php class A {function __toString(){return 'test';}} echo new A();"#,
        b"test",
    );
}

#[test]
fn magic_nested() {
    outputs(
        r#"<?php class A {function __toString(){return 'x';}} class B extends A {} echo (string)(new B());"#,
        b"x",
    );
}

#[test]
fn magic_classes() {
    outputs(
        r#"<?php class A {function __toString(){return 'aaa';}} class B {function __toString(){return 'b';}} $a=new A; $b=new B; echo strlen($a),strlen($b);"#,
        b"31",
    );
}

#[test]
fn magic_interpolation() {
    outputs(
        r#"<?php class A {function __toString(){return 'x';}} $a=new A; echo "$a";"#,
        b"x",
    );
}

#[test]
fn magic_property() {
    outputs(
        r#"<?php class A {public string $s;} class B {function __toString(){return 'ok';}} $a=new A; $a->s=new B; echo $a->s;"#,
        b"ok",
    );
}

#[test]
fn closure_name() {
    outputs(
        r#"<?php echo (int)method_exists('Closure','__INVOKE'),(int)method_exists('Closure','unknown');"#,
        b"10",
    );
}

#[test]
fn has_cursor() {
    outputs(
        r#"<?php echo (int)function_exists('next'),(int)function_exists('prev'),(int)function_exists('gc_enabled');"#,
        b"111",
    );
}

#[test]
fn not_bound() {
    outputs(
        r#"<?php class A{function f(){}}echo (int)is_callable(['A','f']);"#,
        b"0",
    );
}

#[test]
fn bound() {
    outputs(
        r#"<?php class A{function f(){echo (int)is_callable(['A','f']);}}$a=new A;$a->f();"#,
        b"1",
    );
}

#[test]
fn static_check() {
    outputs(
        r#"<?php class A{function f(){} static function s(){echo (int)is_callable(['A','f']);}}A::s();"#,
        b"0",
    );
}

#[test]
fn string_case() {
    outputs(
        r#"<?php class A{function __toString(){return 'aBc';}}echo strtoupper(new A);"#,
        b"ABC",
    );
}

#[test]
fn string_override() {
    outputs(
        r#"<?php class A{function __toString(){return 'a';}}class B extends A{function __toString(){return 'b';}}echo new B;"#,
        b"b",
    );
}

#[test]
fn cursor_text() {
    outputs(
        r#"<?php $a=['x'=>5,'y'=>7];next($a);echo array_key_first($a),key($a),array_key_last($a);"#,
        b"xyy",
    );
}
