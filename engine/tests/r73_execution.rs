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
fn yield_loop_send() {
    outputs(
        r#"<?php function a(){ $d=yield; while(true){ $d=(yield strtoupper($d)); } } $g=a(); echo $g->send('one'),$g->send('two');"#,
        b"ONETWO",
    );
}

#[test]
fn yield_loop_segments() {
    outputs(
        r#"<?php function a(){ for($i=0;$i<2;$i++){echo 'a'; yield $i; echo 'b';} } foreach(a() as $v){echo $v;}"#,
        b"a0ba1b",
    );
}

#[test]
fn yield_key_expr() {
    outputs(
        r#"<?php function a($key){ yield ($key+1)=>8; yield 9; } foreach(a(3) as $k=>$v){echo $k,':',$v,';';}"#,
        b"4:8;5:9;",
    );
}

#[test]
fn yield_finally_return() {
    outputs(
        r#"<?php function a(){try{return 4;}finally{echo "f";return 5;}yield;} $g=a();echo $g->getReturn();"#,
        b"f5",
    );
}

#[test]
fn yield_finally_throw() {
    outputs(
        r#"<?php function a(){try{return 4;}finally{throw new Exception("b");}yield;} $g=a();try{$g->getReturn();}catch(Exception $e){echo $e->getMessage();}echo (int)$g->valid();"#,
        b"b0",
    );
}

#[test]
fn yield_finally_then_yield() {
    outputs(
        r#"<?php function a(){try{echo "a";}finally{echo "b";}yield 8;}foreach(a() as $v){echo $v;}"#,
        b"ab8",
    );
}

#[test]
fn explode_binary() {
    outputs(
        r#"<?php echo bin2hex(implode('|',explode("\0","a\0b\0c")));"#,
        b"617c627c63",
    );
}

#[test]
fn explode_limits() {
    outputs(
        r#"<?php echo implode('|',explode(',','a,b,c,d',2)),'#',implode('|',explode(',','a,b,c,d',-2)),'#',implode('|',explode(',','a,b',0));"#,
        b"a|b,c,d#a|b#a,b",
    );
}

#[test]
fn implode_empty() {
    outputs(
        r#"<?php echo count(explode(',','')),'#',implode('|',explode(',','a,,'));"#,
        b"1#a||",
    );
}

#[test]
fn explode_named() {
    outputs(
        r#"<?php echo implode('|',explode(string:'a:b',separator:':'));"#,
        b"a|b",
    );
}

#[test]
fn find_start() {
    outputs(
        r#"<?php echo strpos('aba','a'),strpos('aba','a',1),(int)(strpos('aba','z')===false);"#,
        b"021",
    );
}

#[test]
fn find_negative() {
    outputs(
        r#"<?php echo strpos('ababa','a',-2),stripos('aBcB','b',1),strpos('abcd','',4);"#,
        b"414",
    );
}

#[test]
fn array_membership() {
    outputs(
        r#"<?php $a=[1,'2',null];echo (int)in_array('1',$a), (int)in_array('1',$a,true), (int)in_array(null,$a,true);"#,
        b"101",
    );
}

#[test]
fn array_search_order() {
    outputs(
        r#"<?php $a=['first'=>'2','second'=>2];echo array_search(2,$a),':',array_search(2,$a,true);"#,
        b"first:second",
    );
}

#[test]
fn array_search_ref() {
    outputs(
        r#"<?php $v=2;$a=[];$a[0]=&$v;$v=7;echo (int)in_array(7,$a,true),array_search(7,$a,true);"#,
        b"10",
    );
}

#[test]
fn string_reverse() {
    outputs(r#"<?php echo bin2hex(strrev("a\0bc"));"#, b"63620061");
}

#[test]
fn split_bad_separator() {
    outputs(
        r#"<?php try{explode("", "abc");}catch(ValueError $e){echo $e->getMessage();}"#,
        b"explode(): Argument #1 ($separator) must not be empty",
    );
}

#[test]
fn find_bad_offset() {
    outputs(
        r#"<?php try{strpos("abc", "a", 4);}catch(ValueError $e){echo $e->getMessage();}"#,
        b"strpos(): Argument #3 ($offset) must be contained in argument #1 ($haystack)",
    );
}

#[test]
fn array_bad_argument() {
    outputs(
        r#"<?php try{in_array(1, 2);}catch(TypeError $e){echo $e->getMessage();}"#,
        b"in_array(): Argument #2 ($haystack) must be of type array, int given",
    );
}

#[test]
fn reverse_coercion() {
    outputs(r#"<?php echo strrev(712);"#, b"217");
}

#[test]
fn find_numeric_offset() {
    outputs(r#"<?php echo strpos("aba", "a", "1");"#, b"2");
}

#[test]
fn magic_runtime_receiver() {
    outputs(
        r#"<?php class MagicA{function __get($key){return 'a'.$key;}}class MagicB extends MagicA{function __get($key){return 'b'.$key;}}function readIt($obj,$key){return $obj->{$key};}echo readIt(new MagicA,'x'),readIt(new MagicB,'y');"#,
        b"axby",
    );
}

#[test]
fn magic_uninitialized() {
    outputs(
        r#"<?php class A{public int $num;function __get($name){echo $name;return 7;}}$a=new A;try{echo $a->num;}catch(Error $e){echo 'initial';}unset($a->num);echo $a->num;$a->num=8;echo $a->num;"#,
        b"initialnum78",
    );
}

#[test]
fn magic_typed_coerce() {
    outputs(
        r#"<?php class A{public int $num;function __get($name){return '5';}}$a=new A;unset($a->num);echo gettype($a->num),$a->num;"#,
        b"integer5",
    );
}

#[test]
fn magic_typed_bad_result() {
    outputs(r#"<?php declare(strict_types=1);class A{public int $num;function __get($name){return null;}}$a=new A;unset($a->num);try{echo $a->num;}catch(TypeError $e){echo $e->getMessage();}"#, b"Value of type null returned from A::__get() must be compatible with unset property A::$num of type int");
}

#[test]
fn magic_read_private() {
    outputs(
        r#"<?php class A{private $num=8;function __get($name){return $this->$name;}}$a=new A;echo $a->num;"#,
        b"8",
    );
}

#[test]
fn magic_read_throw() {
    outputs(
        r#"<?php class A{function __get($k){throw new Exception($k);}}$a=new A;try{$a->foo;}catch(Exception $e){echo $e->getMessage();}try{$a->bar;}catch(Exception $e){echo $e->getMessage();}"#,
        b"foobar",
    );
}

#[test]
fn namespace_nop() {
    outputs(r#"<?php ; ; namespace Z; echo __NAMESPACE__;"#, b"Z");
}

#[test]
fn namespace_keyword() {
    outputs(
        r#"<?php namespace iter\fn {function word(){return __FUNCTION__;}} namespace self {function word(){return __FUNCTION__;}} namespace {use iter\fn; echo fn\word(),self\word();}"#,
        b"iter\\fn\\wordself\\word",
    );
}
