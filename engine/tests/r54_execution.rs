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
fn suspended_instances() {
    outputs("<?php function g($n){echo 's';yield $n;yield $n+1;return 8;} $a=g(1);$b=g(7);echo 'c';echo $a->current();echo $b->current();$a->next();echo $a->current();$a->next();echo $a->getReturn();",b"cs1s728")
}
#[test]
fn global_cell() {
    outputs(
        "<?php $x=1;function f(){global $x;$x+=4;} function h(){f();} h();echo $x;",
        b"5",
    )
}
#[test]
fn anonymous() {
    outputs(
        "<?php $a=new class{public $n=3;function f(){return $this->n;}};echo $a->f();",
        b"3",
    )
}
#[test]
fn magic_read() {
    outputs(
        "<?php class C{function __get($k){return $k;}}$o=new C;echo $o->missing;",
        b"missing",
    )
}
#[test]
fn declared_traits() {
    outputs(
        "<?php trait Entry{} var_dump(trait_exists('ENTRY'));",
        b"bool(true)\n",
    )
}
#[test]
fn closed_enum() {
    outputs(
        "<?php enum Size:string{} var_dump(Size::tryFrom('L'));",
        b"NULL\n",
    )
}
#[test]
fn global_table() {
    outputs("<?php $x=7; $GLOBALS['x']=9; echo $x;", b"9")
}
#[test]
fn reject_outside_linear_domain() {
    for s in ["<?php function g(){while(true){yield 1;}}","<?php function g(){yield from $missing;}","<?php function g(){yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;yield 1;}"]{
 assert!(compile(s.as_bytes(),DEFAULT_LIMITS).is_err())
 }
}
#[test]
fn generator_identity() {
    outputs("<?php function g(){yield 1;} $o=g();var_dump($o instanceof Generator,$o instanceof Iterator);",b"bool(true)\nbool(true)\n")
}
#[test]
fn public_snapshot() {
    outputs("<?php class T {private $x=1;public $v=3;public int $unset;} $o=new T; $a=get_object_vars($o); $o->v=9; echo count($a),$a['v'];foreach($o as $k=>$v){echo $k,$v;}",b"13v9")
}
#[test]
fn existing_cell() {
    outputs("<?php function bump(&$n){$n++;}$x=1;$alias=&$x; for($i=0;$i<1000;$i++){bump($alias);}echo $x;",b"1001")
}
#[test]
fn retained_generator_survives_temporary_collection() {
    outputs("<?php function g(){yield 7;} $held=g();var_dump(g());var_dump(g());echo $held->current();",b"object(Generator)#2 (1) {\n  [\"function\"]=>\n  string(1) \"g\"\n}\nobject(Generator)#2 (1) {\n  [\"function\"]=>\n  string(1) \"g\"\n}\n7")
}
