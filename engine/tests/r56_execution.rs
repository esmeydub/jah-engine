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
fn separate_declarations_and_requests() {
    outputs("<?php function f(){static $i=0;echo ++$i;}function g(){static $i=4;echo ++$i;}f();g();f();g();",b"1526");
}
#[test]
fn static_global_rebinding() {
    outputs(
        "<?php function f(){static $x=10;echo $x;global $x;$x=5;}f();f();echo $x;",
        b"10105",
    );
}
#[test]
fn static_null_once() {
    outputs("<?php function init(){echo 'i';return null;}function f(){static $x=init();var_dump($x);}f();f();",b"iNULL\nNULL\n");
}
#[test]
fn static_cow() {
    outputs(
        "<?php function f(){static $a=[1];$a[0]+=1;return $a;}$x=f();$y=f();echo $x[0],$y[0];",
        b"23",
    );
}
#[test]
fn inherited_storage() {
    outputs(
        "<?php class A{public static $x=3;} class B extends A{} B::$x=7;echo A::$x;",
        b"7",
    );
}
#[test]
fn method_state() {
    outputs("<?php class A{function f(){static $n=0;$n+=1;return $n;}}$a=new A;$b=new A;echo $a->f(),$b->f();",b"12");
}
#[test]
fn strict_widen() {
    outputs(
        "<?php declare(strict_types=1);function f(float $n):float{return $n;}var_dump(f(2));",
        b"float(2)\n",
    );
}
#[test]
fn strict_property() {
    outputs("<?php declare(strict_types=1);class A{public int $n=3;}$o=new A;try{$o->n='7';}catch(TypeError $e){echo 'caught';}echo $o->n;",b"caught3");
}
#[test]
fn terminate_nested() {
    outputs(
        "<?php function f(){echo 'a';exit('b');}try{f();}finally{echo 'c';}echo 'd';",
        b"ab",
    );
}
#[test]
fn status_keeps_output() {
    let p = compile(b"<?php echo 'start';die(12);echo 'bad';", DEFAULT_LIMITS).unwrap();
    for m in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let r = p.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, m);
        assert_eq!(r.output, b"start");
        assert!(matches!(
            r.result,
            Err(php_rust_engine::execution::Error::ExitStatus(12))
        ));
    }
}
#[test]
fn static_limits() {
    let s = format!(
        "<?php function f(){{{}}}",
        (0..129)
            .map(|i| format!("static $v{i};"))
            .collect::<String>()
    );
    assert!(compile(s.as_bytes(), DEFAULT_LIMITS).is_err());
}
