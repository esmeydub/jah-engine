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
fn trait_method() {
    outputs("<?php trait T {function doubleIt($n){return $n*2;}} class Box{use T;} $o=new Box;echo $o->doubleIt(5);",b"10")
}
#[test]
fn enum_identity() {
    outputs("<?php enum Color {case Red;case Blue;} $x=Color::Red; var_dump($x,$x===Color::Red,$x===Color::Blue);",b"enum(Color::Red)\nbool(true)\nbool(false)\n")
}
#[test]
fn closed_jump() {
    outputs(
        "<?php $n=0; again: echo $n; $n++; if($n<3)goto again;",
        b"012",
    )
}
#[test]
fn stable_merge() {
    outputs(
        "<?php $a=[7=>1,'x'=>2];$b=[...$a,'x'=>3, ...[6=>5]];echo $b[0],$b['x'],$b[1],$a['x'];",
        b"1352",
    )
}
#[test]
fn literal_format() {
    outputs(
        "<?php $n=printf('%s=%d%%','size',42);echo $n;",
        b"size=42%8",
    )
}
#[test]
fn constants() {
    outputs(
        "<?php class A {const B=self::C;const C=23;} echo A::B;",
        b"23",
    )
}
#[test]
fn promotion() {
    outputs(
        "<?php class Item{function __construct(public $x){$this->x+=1;}}$a=new Item(6);echo $a->x;",
        b"7",
    )
}
#[test]
fn limits() {
    for s in [
        "<?php trait T {use T;} class Box {use T;}",
        "<?php class A {const X=self::X;} echo A::X;",
        "<?php enum E{case A;} E::A->name='x';",
        "<?php goto a; while(true){a:break;}",
    ] {
        assert!(compile(s.as_bytes(), DEFAULT_LIMITS).is_err(), "{s}");
    }
}
#[test]
fn trait_precedence_with_alias() {
    outputs("<?php trait A { function run(){echo 'a';} } trait B { function run(){echo 'b';} } class C { use A,B { B::run insteadof A; A::run as other; } } $o=new C; $o->run();$o->other();",b"ba")
}
#[test]
fn jump_across_closed_region() {
    outputs(
        "<?php goto next; try {echo 1;} catch(Throwable){} next: try{echo 2;}finally{echo 3;}",
        b"23",
    )
}
