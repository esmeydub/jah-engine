#![forbid(unsafe_code)]
use php_rust_engine::{
    execution::{units, ArrayMode},
    ini::Settings,
};
fn outputs(s: &str, expected: &[u8]) {
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let path = std::env::current_dir().unwrap().join("case.php");
        for predict in [true, false] {
            let out = units::run_configured(
                s.as_bytes().to_vec(),
                path.clone(),
                mode,
                Settings::displayed(),
                predict,
                false,
            )
            .unwrap();
            assert_eq!(out, expected);
        }
    }
}

#[test]
fn hot_method_loop() {
    outputs(
        r#"<?php class Counter{public $n=0;function step($by=1){$this->n+=$by;return $this->n;}}function series($c){for($i=0;$i<8;$i++){yield $c->step();}}$c=new Counter();foreach(series($c) as $v){echo $v;}echo $c->n;"#,
        b"123456788",
    );
}

#[test]
fn same_type_new_receiver() {
    outputs(
        r#"<?php class Box{public $x=0;function add(&$n){$this->x+=$n;return $this->x;}}$a=new Box();$b=new Box();$n=2;foreach([$a,$a,$a,$b,$a,$b] as $o){echo $o->add($n);}echo $a->x,$b->x;"#,
        b"24628484",
    );
}

#[test]
fn polymorphic_inherited_dispatch() {
    outputs(
        r#"<?php class Root{function tag(){return 'r';}}class Mid extends Root{}class Leaf extends Mid{function tag(){return 'l';}}class Other{function tag(){return 'o';}}function names($rows){foreach($rows as $item){yield $item->tag();}}$m=new Mid();$l=new Leaf();$o=new Other();foreach(names([$m,$m,$m,$l,$m,$o,$l,$l,$m]) as $v){echo $v;}"#,
        b"rrrlrollr",
    );
}

#[test]
fn argument_binding_changes_by_receiver() {
    outputs(
        r#"<?php class CopyArg{function run($x){$x+=2;return $x;}}class RefArg{function run(&$x){$x+=1;return $x;}}$a=new CopyArg();$b=new RefArg();$n=1;foreach([$a,$a,$a,$b,$b,$a,$b] as $o){echo $o->run($n);}echo $n;"#,
        b"33323544",
    );
}

#[test]
fn dynamic_name_on_same_receiver() {
    outputs(
        r#"<?php class Runner{function a(){return 'x';}function b(){return 'y';}}function actions($o){foreach(['a','a','a','b','A','B','b','a'] as $method){yield $o->$method();}}foreach(actions(new Runner()) as $v){echo $v;}"#,
        b"xxxyxyyx",
    );
}

#[test]
fn protected_inherited_access() {
    outputs(
        r#"<?php class ParentBox{protected function val($x){return $x+2;}}class ChildBox extends ParentBox{function run(){foreach([1,2,3,4,5] as $v){echo $this->val($v);}}}function objs(){yield new ChildBox();}foreach(objs() as $c){$c->run();}"#,
        b"34567",
    );
}

#[test]
fn alias_added_after_negative_checks() {
    outputs(
        r#"<?php class BaseItem{}class Entry extends BaseItem{}function testAlias($o){yield (int)($o instanceof Alternate);} $e=new Entry();for($i=0;$i<6;$i++){if($i===3){class_alias('BaseItem','Alternate');}echo testAlias($e)->current();}"#,
        b"000111",
    );
}

#[test]
fn late_class_declaration() {
    outputs(
        r#"<?php class BaseItem{}function probe(){yield (int)is_a('FutureItem','BaseItem',true);}for($i=0;$i<6;$i++){if($i===3){class FutureItem extends BaseItem{}}echo probe()->current();}"#,
        b"000111",
    );
}

#[test]
fn interface_inheritance_and_unrelated_class() {
    outputs(
        r#"<?php interface Tag{}interface SubTag extends Tag{}class Marked implements SubTag{}class Derived extends Marked{}class Plain{}function tagged($rows){foreach($rows as $o){yield (int)($o instanceof Tag);}}$a=new Derived();$b=new Plain();foreach(tagged([$a,$a,$a,$b,$a,$b,$b,$a]) as $v){echo $v;}"#,
        b"11101001",
    );
}

#[test]
fn dynamic_type_target() {
    outputs(
        r#"<?php interface Kind{}class Item implements Kind{}class Other{}function flags($o){foreach(['Kind','kind','Item','Other','UnknownType','Kind','ITEM'] as $type){yield (int)($o instanceof $type);}}foreach(flags(new Item()) as $v){echo $v;}"#,
        b"1110011",
    );
}

#[test]
fn closure_captures_per_instance() {
    outputs(
        r#"<?php function build($bias){return function($x)use($bias){yield $x+$bias;};}$a=build(2);$b=build(7);foreach([$a,$a,$a,$b,$a,$b] as $f){echo $f(1)->current();}"#,
        b"333838",
    );
}

#[test]
fn nullsafe_skips_effectful_argument() {
    outputs(
        r#"<?php class Sink{function emit($v){return $v+1;}}function mark(){echo 'm';return 2;}function sequence($rows){foreach($rows as $o){yield $o?->emit(mark());}}$s=new Sink();foreach(sequence([$s,$s,$s,null,$s,null]) as $v){echo $v,'/';}"#,
        b"m3/m3/m3//m3//",
    );
}

#[test]
fn named_argument_reordering_per_class() {
    outputs(
        r#"<?php class First{function code($x=1,$y=2){return $x.$y;}}class Second{function code($y=3,$x=4){return $x.$y;}}function codes($rows){foreach($rows as $o){yield $o->code(y:7);}}$a=new First();$b=new Second();foreach(codes([$a,$a,$a,$b,$a,$b]) as $v){echo $v,'/';}"#,
        b"17/17/17/47/17/47/",
    );
}

#[test]
fn nested_method_effect_order() {
    outputs(
        r#"<?php class Steps{function mark($n){echo $n;return $n+1;}function pair($x,$y){return $x.$y;}}function seq($s){foreach([1,2,3,4] as $i){yield $s->pair($s->mark($i),$s->mark($i+1));}}foreach(seq(new Steps()) as $v){echo $v,'/';}"#,
        b"1223/2334/3445/4556/",
    );
}

#[test]
fn receiver_reassigned_during_argument() {
    outputs(
        r#"<?php class First{function answer($v){return 'a'.$v;}}class Second{function answer($v){return 'b'.$v;}}function replaceIt(&$receiver,$next){$receiver=$next;return 1;}function change($a,$b){$o=$a;foreach([$a,$a,$b,$a,$b,$b] as $next){yield $o->answer(replaceIt($o,$next));}}foreach(change(new First(),new Second()) as $v){echo $v;}"#,
        b"a1a1a1b1a1b1",
    );
}

#[test]
fn alias_instances_and_subclasses() {
    outputs(
        r#"<?php class BaseThing{function value(){yield 3;}}class Thing extends BaseThing{}class_alias('Thing','AliasThing');$o=new Thing();$p=new AliasThing();foreach([$o,$o,$p,$p,$o,$p] as $v){echo $v->value()->current(),(int)($v instanceof AliasThing),(int)is_subclass_of($v,'BaseThing');}"#,
        b"311311311311311311",
    );
}

#[test]
fn builtin_exception_hierarchy() {
    outputs(
        r#"<?php function seq(){yield new RuntimeException();}foreach(seq() as $g){foreach(['Exception','Throwable','Exception','RuntimeException','Countable','Throwable'] as $t){echo (int)($g instanceof $t);}}"#,
        b"111101",
    );
}

#[test]
fn fallback_after_direct_calls() {
    outputs(
        r#"<?php class Direct{function calc($n){return $n+1;}}class Other{function calc($n){return $n+5;}}function invokeEach($rows){foreach($rows as $o){yield $o->calc(3);}}$a=new Direct();$b=new Other();foreach(invokeEach([$a,$a,$a,$b,$a,$b]) as $v){echo $v;}"#,
        b"444848",
    );
}
