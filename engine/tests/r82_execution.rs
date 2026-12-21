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
fn ref_switch() {
    outputs(
        r#"<?php function addto(&$x,$step=2){$x=$x+$step;yield $x;} $a=1;$b=8;echo addto($a)->current(),addto($b,1)->current(),addto($a,3)->current(),$a,$b;"#,
        b"39669",
    );
}

#[test]
fn method_ref_positions() {
    outputs(
        r#"<?php trait Adjust{function mix($by,&$v,$bias=1){$v=$v+$by+$bias;}}class Calc{use Adjust;} $c=new Calc();$a=4;$b=1;$c->mix(2,$a);$c->mix(3,$b,2);echo $a,$b;"#,
        b"76",
    );
}

#[test]
fn named_method_repeat() {
    outputs(
        r#"<?php trait Form{function label($a='a',$b='b',$c='c'){return $a.$b.$c;}} class Page{use Form;} $p=new Page();echo $p->label(c:'x'),$p->label(b:'y',a:'z'),$p->label();"#,
        b"abxzycabc",
    );
}

#[test]
fn variadic_frames() {
    outputs(
        r#"<?php function seq($first=4,...$tail){yield $first;yield from $tail;} foreach(seq() as $x)echo $x;foreach(seq(2,3,6) as $x)echo $x;foreach(seq(8) as $x)echo $x;"#,
        b"42368",
    );
}

#[test]
fn default_array_cow() {
    outputs(
        r#"<?php function appendone($n,$a=[4]){$a[]=$n;yield from $a;} foreach(appendone(5) as $x)echo $x;foreach(appendone(6,[8]) as $x)echo $x;foreach(appendone(7) as $x)echo $x;"#,
        b"458647",
    );
}

#[test]
fn fresh_object_default() {
    outputs(
        r#"<?php class Cell{public $n=1;}function step($c=new Cell()){$c->n=$c->n+1;yield $c->n;} $v=new Cell();echo step()->current(),step($v)->current(),step($v)->current(),step()->current();"#,
        b"2232",
    );
}

#[test]
fn promoted_field_default() {
    outputs(
        r#"<?php class Label{function __construct(public string $name='a'){}function chars(){yield $this->name;}}$a=new Label();$b=new Label('b');echo $a->chars()->current(),$b->chars()->current(),$a->chars()->current();"#,
        b"aba",
    );
}

#[test]
fn closure_default_capture() {
    outputs(
        r#"<?php function factory($k){return function($x=2)use($k){yield $k*$x;};}$a=factory(4);$b=factory(3);echo $a()->current(),$b(3)->current(),$a(1)->current();"#,
        b"894",
    );
}

#[test]
fn inherit_method_defaults() {
    outputs(
        r#"<?php class BaseRow{function v($n=2){yield $n;}} class SubRow extends BaseRow{function v($n=7){yield $n+1;}}foreach([new BaseRow(),new SubRow(),new BaseRow()] as $r){echo $r->v()->current();}"#,
        b"282",
    );
}

#[test]
fn repeated_operator_order() {
    outputs(
        r#"<?php function evaluate($a,$b,$c){yield $a-$b-$c*2;yield ($a-$b)*$c+1;}foreach(evaluate(9,2,3) as $v)echo $v,'/';foreach(evaluate(8,1,2) as $v)echo $v,'/';"#,
        b"1/22/3/15/",
    );
}

#[test]
fn short_circuit_and_or() {
    outputs(
        r#"<?php function touchit($n){echo $n;return true;}function checkit($b){yield $b && touchit(1);yield $b || touchit(2);} foreach([true,false,true] as $v){foreach(checkit($v) as $x){echo (int)$x;}}"#,
        b"111021111",
    );
}

#[test]
fn coalesce_side_effect() {
    outputs(
        r#"<?php function fallback(){echo 'f';return 9;}function pick($x){yield $x??fallback();}foreach([0,null,2,null] as $x){echo pick($x)->current();}"#,
        b"0f92f9",
    );
}

#[test]
fn ternary_branches() {
    outputs(
        r#"<?php function mark($x){echo 'm';return $x;}function choose($x){yield $x>1?mark($x+3):mark($x*2);}foreach([1,2,0] as $x){echo choose($x)->current();}"#,
        b"m2m5m0",
    );
}

#[test]
fn read_hook_current_value() {
    outputs(
        r#"<?php class Meter{public int $count=2;public int $value{get => $this->count*3+1;}}$a=new Meter();$b=new Meter();echo $a->value;$a->count=4;echo $a->value,$b->value;"#,
        b"7137",
    );
}

#[test]
fn nested_calls_default() {
    outputs(
        r#"<?php function twice($x,$by=2){return $x*$by;}function combine($x){yield twice(twice($x)+1,3)-twice($x,4);}echo combine(1)->current(),combine(3)->current();"#,
        b"59",
    );
}

#[test]
fn recursion_defaults() {
    outputs(
        r#"<?php function sumdown($n,$bias=1){if($n===0){return $bias;}return $n+sumdown($n-1,$bias);}function sums(){yield sumdown(3);yield sumdown(2,4);yield sumdown(1);}foreach(sums() as $n)echo $n;"#,
        b"772",
    );
}

#[test]
fn nested_groups() {
    outputs(
        r#"<?php function g(){yield [[],[b'x',B"y"],[]];} foreach(g() as $a){echo $a[1][0],$a[1][1];}"#,
        b"xy",
    );
}

#[test]
fn xor_once() {
    outputs(
        r#"<?php function f($a,$b){yield ($a xor $b);}foreach([true,false] as $flag){echo (int)f($flag,true)->current();}"#,
        b"01",
    );
}

#[test]
fn skip_branch() {
    outputs(
        r#"<?php function g($x){yield $x?12/$x:9;}echo g(0)->current(),g(3)->current();"#,
        b"94",
    );
}
