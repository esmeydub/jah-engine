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
fn flow_destructure() {
    outputs(
        r#"<?php function series($a){list($b,$c)=[$a,$a+1];while($b<4){yield $b;[$b,$c]=[$c,$b+$c];}}foreach(series(1) as $v){echo $v;}"#,
        b"123",
    );
}

#[test]
fn flow_cursor() {
    outputs(
        r#"<?php function reverse($a){end($a);while(null!==$k=key($a)){yield $k=>current($a);prev($a);}}foreach(reverse(['a'=>1,'b'=>2]) as $k=>$v){echo $k,$v;}"#,
        b"b2a1",
    );
}

#[test]
fn flow_unrelated_type() {
    outputs(
        r#"<?php function twice(int $x):int{return $x*2;}function seq(){yield twice(3);}foreach(seq() as $x){echo $x;}"#,
        b"6",
    );
}

#[test]
fn flow_catch() {
    outputs(
        r#"<?php function g(){try{throw new Exception('x');}catch(Exception $e){echo $e->getMessage();}finally{echo 'f';}yield 9;}foreach(g() as $v){echo $v;}"#,
        b"xf9",
    );
}

#[test]
fn flow_catch_return() {
    outputs(
        r#"<?php function g(){yield 7;try{throw new Exception('x');}catch(Exception $e){return $e->getMessage();}}$g=g();echo $g->current();$g->next();echo $g->getReturn();"#,
        b"7x",
    );
}

#[test]
fn flow_transparent_finally() {
    outputs(
        r#"<?php function g(){try{yield 7;return 8;}finally{;}}$g=g();echo $g->current();$g->next();echo $g->getReturn();"#,
        b"78",
    );
}

#[test]
fn basename_suffix() {
    outputs(
        r#"<?php echo basename(path:'/a/b//name.txt/',suffix:'.txt'),':',basename('name','name'),':',basename('///');"#,
        b"name:name:",
    );
}

#[test]
fn dirname_levels() {
    outputs(
        r#"<?php echo dirname('/a//b/c///',2),':',dirname('a',PHP_INT_MAX),':',dirname(''),':',dirname('/a/',2);"#,
        b"/a:.::/",
    );
}

#[test]
fn dirname_illegal_levels() {
    outputs(
        r#"<?php try{dirname('x',0);}catch(ValueError $e){echo $e->getMessage();}"#,
        b"dirname(): Argument #2 ($levels) must be greater than or equal to 1",
    );
}

#[test]
fn quantity_bases() {
    outputs(
        r#"<?php echo ini_parse_quantity('0x0BEEF'),'|',ini_parse_quantity('-0o14k'),'|',ini_parse_quantity(' +0b11M '),'|',ini_parse_quantity('');"#,
        b"48879|-12288|3145728|0",
    );
}

#[test]
fn quantity_warning_suppression() {
    outputs(
        r#"<?php echo @ini_parse_quantity('0x+0'),'|',@ini_parse_quantity('1KM'),'|',@ini_parse_quantity('9223372036854775808'),'|',@ini_parse_quantity('18446744073709551617K');"#,
        b"0|1048576|-9223372036854775808|-1024",
    );
}

#[test]
fn extrema_values() {
    outputs(
        r#"<?php echo min(8,2,3),':',max([5,7,2]),':',min(['x'=>4,'a'=>1]),':',max('z','a');"#,
        b"2:7:1:z",
    );
}

#[test]
fn extrema_order() {
    outputs(
        r#"<?php echo gettype(min(2,'2')),':',gettype(max(2,'2'));"#,
        b"string:integer",
    );
}

#[test]
fn extrema_errors() {
    outputs(r#"<?php try{max([]);}catch(ValueError $e){echo $e->getMessage();}try{min(5);}catch(TypeError $e){echo '!', $e->getMessage();}"#, b"max(): Argument #1 ($value) must contain at least one element!min(): Argument #1 ($value) must be of type array, int given");
}

#[test]
fn property_array_literal() {
    outputs(
        r#"<?php class Bag{public $items=array(2=>'a','z'=>5,9,'02'=>8);} $a=new Bag();echo $a->items[2],$a->items['z'],$a->items[3],$a->items['02'];"#,
        b"a598",
    );
}

#[test]
fn property_typed_array() {
    outputs(
        r#"<?php class Bag{public array $items=['k'=>[1,2]];} $a=new Bag();echo $a->items['k'][1];"#,
        b"2",
    );
}

#[test]
fn property_array_cow() {
    outputs(
        r#"<?php class Bag{public array $items=['k'=>[1,2]];} $a=new Bag();$b=new Bag();$a->items['k'][1]=7;echo $a->items['k'][1],$b->items['k'][1];"#,
        b"72",
    );
}

#[test]
fn property_array_inheritance() {
    outputs(
        r#"<?php class ParentBag{protected array $data=['n'=>4];public function read(){return $this->data['n'];}}class ChildBag extends ParentBag{} $b=new ChildBag();echo $b->read();"#,
        b"4",
    );
}

#[test]
fn property_array_magic() {
    outputs(
        r#"<?php class Bag{private $items=array('a'=>'');function __isset($name){return isset($this->items[$name]);}function __get($name){return $this->items[$name];}} $a=new Bag();echo (int)isset($a->a),(int)empty($a->a),$a->x??'missing';"#,
        b"11missing",
    );
}

#[test]
fn property_array_key() {
    outputs(
        r#"<?php class Bag{public array $items=[null=>1,true=>2,false=>3,'8'=>4,5*(2+1)];} $a=new Bag();echo $a->items[''],$a->items[1],$a->items[0],$a->items[8],$a->items[9];"#,
        b"123415",
    );
}

#[test]
fn property_array_result() {
    outputs(
        r#"<?php class Box{public array $a=[1];} $box=new Box();$copy=$box->a;echo ($box->a[0]=3),$box->a[0],$copy[0];"#,
        b"331",
    );
}

#[test]
fn import_trait() {
    outputs(
        r#"<?php namespace Mod {trait One{function f(){return __TRAIT__.':'.__CLASS__;}}} namespace User {use Mod\One as T;class A {use T;} $a=new A;echo $a->f();}"#,
        b"Mod\\One:User\\A",
    );
}

#[test]
fn adapt_trait() {
    outputs(
        r#"<?php namespace P {trait A{function f(){return 'a';}} trait B{function f(){return 'b';}}} namespace Q {use P\A as X;use P\B;class C{use X,B{X::f insteadof B;B::f as other;}}$c=new C;echo $c->f(),$c->other();}"#,
        b"ab",
    );
}

#[test]
fn literal_ns_alias() {
    outputs(
        r#"<?php namespace Foo;class Original{function tag(){return __CLASS__;}}class_alias('Foo\Original','Foo\Alternate');$x=new Alternate;echo $x->tag(),(int)class_exists('Foo\Alternate');"#,
        b"Foo\\Original1",
    );
}
