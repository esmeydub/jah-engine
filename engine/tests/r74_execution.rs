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
fn gen_readonly_builtin() {
    outputs(
        r#"<?php function a(){$v=yield;while(true){$v=(yield strrev($v));}}$g=a();echo $g->send('abc'),$g->send('def');"#,
        b"cbafed",
    );
}

#[test]
fn gen_iter_resumption() {
    outputs(
        r#"<?php function g($a){foreach($a as $k=>$v){echo 'b';$r=(yield $k=>$v);echo $r;}return 9;}$g=g(['a'=>4,'b'=>5]);echo $g->key(),$g->current();echo $g->send('x');$g->send('y');echo $g->getReturn();"#,
        b"ba4xb5y9",
    );
}

#[test]
fn gen_iter_explicit_and_implicit() {
    outputs(
        r#"<?php function g($a){foreach($a as $k=>$v){yield $k=>$v;}}foreach(g([8=>4,'b'=>5]) as $k=>$v){echo $k,':',$v,';';}"#,
        b"8:4;b:5;",
    );
}

#[test]
fn gen_loop_keyed() {
    outputs(
        r#"<?php function g(){for($i=0;$i<2;$i++){yield ($i+5)=>$i;}}foreach(g() as $k=>$v){echo $k,':',$v,';';}"#,
        b"5:0;6:1;",
    );
}

#[test]
fn gen_range_once() {
    outputs(
        r#"<?php function bounded($n){foreach(range(1,$n) as $v){yield $v;}} foreach(bounded(3) as $v){echo $v;}"#,
        b"123",
    );
}

#[test]
fn gen_while_return() {
    outputs(
        r#"<?php function g($i){while($i<2){yield $i;$i=$i+1;}return 10+$i;}$g=g(1);echo $g->current();$g->next();echo $g->getReturn();"#,
        b"112",
    );
}

#[test]
fn substring_tails() {
    outputs(
        r#"<?php echo strstr('aBcabc','abc'),':',stristr('aBcabc','abc'),':',stristr('ZaBc','aB',true),':',strchr('abc','b',true);"#,
        b"abc:aBcabc:Z:a",
    );
}

#[test]
fn last_byte_tail() {
    outputs(
        r#"<?php echo strrchr('ababa','ab',true),':',bin2hex(strrchr("a\0b",'')),':',(int)(strrchr('ab','')===false);"#,
        b"abab:0062:1",
    );
}

#[test]
fn slash_conversion() {
    outputs(
        r#"<?php echo bin2hex(stripslashes(chr(92).'0'.chr(92).'q'.chr(92).chr(92).chr(92)));"#,
        b"00715c",
    );
}

#[test]
fn slash_coercion() {
    outputs(r#"<?php echo stripslashes(128);"#, b"128");
}

#[test]
fn division_ieee() {
    outputs(
        r#"<?php var_dump(fdiv(0,0),fdiv(1,-0.0),fdiv(1,0),fdiv(6,4));"#,
        b"float(NAN)\nfloat(-INF)\nfloat(INF)\nfloat(1.5)\n",
    );
}

#[test]
fn division_strict_integers() {
    outputs(r#"<?php declare(strict_types=1);echo fdiv(7,2);"#, b"3.5");
}

#[test]
fn integer_conversion() {
    outputs(
        r#"<?php echo intval('1.2345e9'),':',intval('  -0xF',0),':',intval('+0b11',2),':',intval('09',0),':',intval(' 101',2),':',intval([0]);"#,
        b"1234500000:-15:3:0:5:1",
    );
}

#[test]
fn integer_saturated() {
    outputs(
        r#"<?php echo intval('-9223372036854775809',16),':',intval('9223372036854775808',10),':',intval('12',37);"#,
        b"-9223372036854775808:9223372036854775807:0",
    );
}

#[test]
fn tail_named() {
    outputs(
        r#"<?php echo strstr(needle:'b',before_needle:true,haystack:'ab');"#,
        b"a",
    );
}

#[test]
fn divide_weak() {
    outputs(r#"<?php echo fdiv('7.5',2);"#, b"3.75");
}

#[test]
fn parent_class_declared() {
    outputs(
        r#"<?php namespace T;class A{} class B extends A{} class C extends B{} $c=new C; echo get_parent_class($c),':',get_parent_class('\\T\\B'),':',(int)(get_parent_class(A::class)===false);"#,
        b"T\\B:T\\A:1",
    );
}

#[test]
fn parent_class_builtin() {
    outputs(
        r#"<?php echo get_parent_class(new RuntimeException),':',get_parent_class('TypeError'),':',(int)(get_parent_class(new stdClass)===false);"#,
        b"Exception:Error:1",
    );
}

#[test]
fn parent_class_scope() {
    outputs(
        r#"<?php class A{} class B extends A{function show(){return @get_parent_class();}} class C extends B{} $c=new C;echo $c->show(),':',(int)(@get_parent_class()===false);"#,
        b"A:1",
    );
}

#[test]
fn parent_class_invalid() {
    outputs(r#"<?php try{get_parent_class('missing');}catch(TypeError $e){echo $e->getMessage();}"#, b"get_parent_class(): Argument #1 ($object_or_class) must be an object or a valid class name, string given");
}

#[test]
fn magic_presence_inherited() {
    outputs(
        r#"<?php class A{protected $key=5;function __isset($name){echo $name;return true;}function __get($name){echo 'g';return 0;}} class B extends A{} function test($a,$k){echo (int)isset($a->{$k}),(int)empty($a->{$k}),$a->{$k}??8;}test(new B,'key');"#,
        b"key1keyg1keyg0",
    );
}

#[test]
fn magic_quiet_only_get() {
    outputs(
        r#"<?php class A{function __get($n){echo 'g';return 7;}} $a=new A;echo (int)isset($a->x),(int)empty($a->x),$a->x??3;"#,
        b"01g7",
    );
}

#[test]
fn magic_quiet_only_check() {
    outputs(
        r#"<?php class A{function __isset($n){echo 's';return true;}} $a=new A;echo (int)isset($a->x),(int)empty($a->x),$a->x??3;"#,
        b"s1s1s3",
    );
}

#[test]
fn magic_quiet_short_circuit() {
    outputs(
        r#"<?php class A{function __isset($n){echo $n;return false;} function __get($n){echo 'g';return 7;}} $a=new A;echo (int)isset($a->x,$a->y),(int)empty($a->z),$a->w??3;"#,
        b"x0z1w3",
    );
}

#[test]
fn magic_quiet_throws() {
    outputs(
        r#"<?php class A{function __isset($n){throw new Exception($n);}}$a=new A;try{isset($a->x);}catch(Exception $e){echo $e->getMessage();}try{echo $a->y??'n';}catch(Exception $e){echo $e->getMessage();}"#,
        b"xy",
    );
}

#[test]
fn magic_quiet_names_once() {
    outputs(
        r#"<?php class A{function __isset($n){echo $n;return true;} function __get($n){echo $n;return 5;}} function prop(){echo 'p';return 'x';}$a=new A;echo $a->{prop()}??8;"#,
        b"pxx5",
    );
}

#[test]
fn magic_quiet_intermediate() {
    outputs(
        r#"<?php class A{function __get($k){echo 'g';return ['key'=>4];}}$a=new A;echo (int)isset($a->y['key']),(int)empty($a->y['key']),$a->y['key']??9;"#,
        b"g1g0g4",
    );
}

#[test]
fn magic_write_inherited() {
    outputs(
        r#"<?php class A{public $memory; function __set($name,$value){echo $name;$this->memory=$value;return 99;}}class B extends A{} $a=new B;echo ($a->x=7),$a->memory;"#,
        b"x77",
    );
}

#[test]
fn magic_unset_inherited() {
    outputs(
        r#"<?php class A{public $memory;function __unset($name){$this->memory=$name;}}class B extends A{}$a=new B;unset($a->x);echo $a->memory;"#,
        b"x",
    );
}

#[test]
fn magic_write_throws() {
    outputs(
        r#"<?php class A{function __set($name,$value){throw new Exception($name);}} class B extends A{}$a=new B;try{$a->x=1;}catch(Exception $e){echo $e->getMessage();}try{$a->y=2;}catch(Exception $e){echo $e->getMessage();}"#,
        b"xy",
    );
}

#[test]
fn attribute_group() {
    outputs(
        r#"<?php class Base{function f(){echo 'base';}}class Child extends Base{#[Override, Deprecated,] function f(){echo 'child';}}$obj=new Child;@$obj->f();"#,
        b"child",
    );
}

#[test]
fn attribute_group_absolute() {
    outputs(
        r#"<?php namespace Example;class Base{function f(){}}class Child extends Base{#[\Override, \Deprecated(since:'1', message:'use g()')] function f(){echo 'method';}}$obj=new Child;@$obj->f();"#,
        b"method",
    );
}

#[test]
fn const_spread() {
    outputs(
        r#"<?php const A = [...[5, 'x'=>1], ...array(7, 'x'=>4)];echo A[0],A['x'],A[1];"#,
        b"547",
    );
}

#[test]
fn const_nullsafe() {
    outputs(r#"<?php const A = null?->prop;echo (int)(A===null);"#, b"1");
}

#[test]
fn class_const_expression() {
    outputs(
        r#"<?php class A{const N=2;}class B extends A{const N=3*parent::N;}const Q=B::N+1;echo Q;"#,
        b"7",
    );
}
