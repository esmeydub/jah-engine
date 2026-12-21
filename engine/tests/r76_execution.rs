#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile_with_php_diagnostics as compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
fn outputs(s: &str, expected: &[u8]) {
    let program = compile(s.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (outcome, fatal) =
            program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"case.php", true);
        assert!(fatal.is_none(), "{mode:?}: {fatal:?}");
        outcome.result.unwrap();
        assert_eq!(outcome.output, expected, "{mode:?}");
    }
}

#[test]
fn flow_value_consumer() {
    outputs(
        r#"<?php function &seq(){$a=3;yield $a;return 8;}$x=seq();echo $x->current();$x->next();echo $x->getReturn();"#,
        b"38",
    );
}

#[test]
fn flow_delegation_call() {
    outputs(
        r#"<?php function a(){yield 1;return 8;}function consume($n){echo $n;}function b(){consume(yield from a());yield 3;}foreach(b() as $v){echo $v;}"#,
        b"183",
    );
}

#[test]
fn flow_object_type() {
    outputs(
        r#"<?php function steps():object|callable{yield 4;}function values():mixed{yield 9;}echo steps()->current(),values()->current();"#,
        b"49",
    );
}

#[test]
fn flow_finally_resume() {
    outputs(
        r#"<?php function g(){try{echo 'x';yield 1;echo 'y';}finally{echo 'f';yield 2;echo 'z';}echo 'q';}foreach(g() as $n){echo $n;}"#,
        b"x1yf2zq",
    );
}

#[test]
fn flow_finally_return() {
    outputs(
        r#"<?php function g($a){for($i=1;$i<=$a;$i++){try{return 4;}finally{yield $i;}}}$x=g(2);echo $x->current();$x->next();echo $x->getReturn(),(int)g(0)->valid();"#,
        b"140",
    );
}

#[test]
fn flow_finally_override() {
    outputs(
        r#"<?php function g(){try{yield 7;}finally{return 9;}}$x=g();echo $x->current();$x->next();echo $x->getReturn();"#,
        b"79",
    );
}

#[test]
fn flow_finally_throw() {
    outputs(
        r#"<?php function g(){try{throw new Exception('a');}finally{yield 3;}}$x=g();echo $x->current();try{$x->next();}catch(Exception $e){echo $e->getMessage();}"#,
        b"3a",
    );
}

#[test]
fn flow_private_fields() {
    outputs(
        r#"<?php function g($item){$result=$item+1;yield $result;return $item;} $x=g(3);echo $x->current();$x->next();echo $x->getReturn();"#,
        b"43",
    );
}

#[test]
fn flow_nested_loop() {
    outputs(
        r#"<?php function g(){yield 1;yield 2;}foreach(g() as $i){foreach(g() as $j){echo $i,$j;}}"#,
        b"11122122",
    );
}

#[test]
fn flow_delegated_send() {
    outputs(
        r#"<?php function g(){yield from [yield 2];}$x=g();echo $x->current(),$x->send(8);"#,
        b"28",
    );
}

#[test]
fn flow_injected() {
    outputs(
        r#"<?php function g(){try{yield 1;}finally{yield 2;}}$g=g();echo $g->current(),$g->throw(new Exception('z'));try{$g->next();}catch(Exception $e){echo $e->getMessage();}"#,
        b"12z",
    );
}

#[test]
fn flow_member_name() {
    outputs(
        r#"<?php class Box{function yield(){return 4;}}function g($x){yield $x->yield();}echo g(new Box())->current();"#,
        b"4",
    );
}

#[test]
fn magic_scoped_parent() {
    outputs(
        r#"<?php class Base{protected function f($x=4){return $x;}}class Derived extends Base{public function f($x=5){return parent::f()+$x;}} $x=new Derived;echo $x->f();"#,
        b"9",
    );
}

#[test]
fn magic_parent_ctor() {
    outputs(
        r#"<?php class Base{public $x;function __construct($x){$this->x=$x;}}class Derived extends Base{function __construct(){parent::__construct(5);}}$x=new Derived;echo $x->x;"#,
        b"5",
    );
}

#[test]
fn magic_failed_ctor() {
    outputs(
        r#"<?php class A{function fail(){throw new Exception('caught');}function __construct(){self::fail();}function __destruct(){echo 'bad';}}try{new A();}catch(Exception $e){echo $e->getMessage();}"#,
        b"caught",
    );
}

#[test]
fn magic_abstract() {
    outputs(
        r#"<?php abstract class A{abstract public static function f();}try{A::f();}catch(Error $e){echo $e->getMessage();}"#,
        b"Cannot call abstract method A::f()",
    );
}

#[test]
fn magic_static_typed() {
    outputs(
        r#"<?php class C{public static function __callStatic(string $name,array $args):string{return $name;}} echo C::Hello(1);"#,
        b"Hello",
    );
}

#[test]
fn magic_nested_cleanup() {
    outputs(
        r#"<?php class Inner{function __destruct(){echo 'i';}}class Outer{public $v;function __destruct(){$this->v=new Inner;echo 'o';}}$a=new Outer;"#,
        b"oi",
    );
}

#[test]
fn magic_match_this() {
    outputs(
        r#"<?php class Box{function same($other){return match($this){$other=>'yes',default=>'no'};}}$b=new Box;echo $b->same($b),$b->same(new Box);"#,
        b"yesno",
    );
}

#[test]
fn magic_remove_index() {
    outputs(
        r#"<?php class C{public $xs=[3,4];function drop(){unset($this->xs[0]);return count($this->xs);}}$c=new C;echo $c->drop();"#,
        b"1",
    );
}

#[test]
fn magic_quiet_missing() {
    outputs(
        r#"<?php class C{function check(){return empty($this->notHere[0]);}}$c=new C;echo (int)$c->check();"#,
        b"1",
    );
}

#[test]
fn magic_unwind_cleanup() {
    outputs(
        r#"<?php class Item{function __destruct(){echo 'item';}}class Box{public $v;function __construct(){$this->v=new Item;throw new Exception;}function __destruct(){echo 'bad';}}try{new Box;}catch(Exception $e){echo 'caught';}"#,
        b"itemcaught",
    );
}

#[test]
fn globals_late_arrow() {
    outputs(
        r#"<?php $v=1;$read=fn()=>$GLOBALS['v'];$v=2;echo $read();"#,
        b"2",
    );
}

#[test]
fn globals_chain() {
    outputs(
        r#"<?php function &inner($n){global $x;return $x;}function &outer(){return inner(null);} $x=1;$a=&outer();$a=3;echo $x;"#,
        b"3",
    );
}

#[test]
fn globals_argument() {
    outputs(
        r#"<?php function put(&$x){$x=7;}function &fetch(){global $x;return $x;}$x=4;put(fetch());echo $x;"#,
        b"7",
    );
}

#[test]
fn globals_separation() {
    outputs(
        r#"<?php function &access(){global $x;return $x;}$x=4;$copy=access();$alias=&access();$alias++;echo $copy,$x;"#,
        b"45",
    );
}

#[test]
fn globals_local_fresh() {
    outputs(
        r#"<?php function &fresh(){ $v='abc';return $v;} $a=&fresh();$b=&fresh();$a='z';echo $a,$b;"#,
        b"zabc",
    );
}

#[test]
fn globals_array_ref() {
    outputs(
        r#"<?php function &table(){return $GLOBALS['a'];}$a=[4];echo ($h=&table())[0];$h[]=7;echo $a[1];"#,
        b"47",
    );
}

#[test]
fn globals_bind_expr() {
    outputs(r#"<?php $x=4;$s=($a=&$x);$a++;echo $s,$x;"#, b"45");
}

#[test]
fn globals_bind_prop_expr() {
    outputs(
        r#"<?php class Box{public $v;} $box=new Box();$x=3;echo ($box->v=&$x);$x++;echo $box->v;"#,
        b"34",
    );
}

#[test]
fn globals_bind_drain() {
    outputs(
        r#"<?php class Drop{function __destruct(){global $old;$old=42;}} $old=new Drop();$x=1;echo ($old=&$x),$x;"#,
        b"4242",
    );
}

#[test]
fn trait_abstract_order() {
    outputs(
        r#"<?php trait Req{abstract function go();}trait Impl{function go(){return 3;}} class A{use Req,Impl;}class B{use Impl,Req;}echo (new A)->go(),(new B)->go();"#,
        b"33",
    );
}

#[test]
fn trait_inherited_req() {
    outputs(
        r#"<?php trait T{abstract function tick($n);function call(){return $this->tick(5);}}class Base{function tick($x):int{return $x+1;}} class C extends Base{use T;}echo (new C)->call();"#,
        b"6",
    );
}

#[test]
fn trait_class_wins() {
    outputs(
        r#"<?php trait T{function value(){return 2;}}class A{use T{value as other;} function other(){return 4;}}$a=new A;echo $a->value(),$a->other();"#,
        b"24",
    );
}

#[test]
fn trait_private_requirement() {
    outputs(
        r#"<?php trait T{abstract public function go(int $i);function run(){return $this->go(4);}}class C{use T; private function go(int $j):int{return $j*3;}}echo (new C)->run();"#,
        b"12",
    );
}

#[test]
fn property_unset_class() {
    outputs(
        r#"<?php class C{public $v='x';} $x=new C; unset($x->v);unset($x->v);unset($x->no); echo (int)isset($x->v);$x->v=4;echo $x->v;"#,
        b"04",
    );
}
