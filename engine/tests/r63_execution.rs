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
fn missing() {
    outputs(
        r#"<?php class A{function __call(mixed $n,iterable $a){echo $n,count($a);}}$o=new A;$o->MiX(1,2);"#,
        b"MiX2",
    );
}

#[test]
fn dynamic() {
    outputs(
        r#"<?php class A{function __call($n,$a){echo $n,$a[0];}}$o=new A;$k="foo";$o->$k(9);"#,
        b"foo9",
    );
}

#[test]
fn object_cb() {
    outputs(
        r#"<?php class A{function __call($n,$a){echo $n,$a[1];}}$o=new A;$f=[$o,"ab"];$f(1,2);"#,
        b"ab2",
    );
}

#[test]
fn static_cb() {
    outputs(
        r#"<?php class A{static function __callStatic($n,$a){echo $n,count($a);}}call_user_func("A::Ab",1,2,3);"#,
        b"Ab3",
    );
}

#[test]
fn static_array() {
    outputs(
        r#"<?php class A{static function __callStatic($n,$a){echo $n,count($a);}}$f=["A","Ab"];$f();"#,
        b"Ab0",
    );
}

#[test]
fn inherited() {
    outputs(
        r#"<?php class A{function __call($n,$a){echo $n;}}class B extends A{function f(){parent::test();}}$b=new B;$b->f();"#,
        b"test",
    );
}

#[test]
fn scope() {
    outputs(
        r#"<?php class A{function __call($n,$a){echo $n;}function f(){self::Ab();static::Cd();}}$a=new A;$a->f();"#,
        b"AbCd",
    );
}

#[test]
fn snapshot() {
    outputs(
        r#"<?php class A{function __call($n,$a){$x=$a[0];$x[0]=9;echo $x[0];}}$o=new A;$f=[$o,"x"];$v=[4];$f($v);echo $v[0];"#,
        b"94",
    );
}

#[test]
fn offset() {
    outputs(
        r#"<?php try{$a=[];$a[[]]=1;}catch(TypeError $e){echo count($a);}"#,
        b"0",
    );
}

#[test]
fn halt() {
    outputs(
        r#"<?php echo "ok";__halt_compiler(); <payload> <?php echo 42;"#,
        b"ok",
    );
}

#[test]
fn literal() {
    outputs(
        r#"<?php echo "__halt_compiler();";echo 123;"#,
        b"__halt_compiler();123",
    );
}

#[test]
fn alias_key() {
    outputs(
        r#"<?php class A{}$a=[];$b=$a;try{$a[new A]=7;}catch(TypeError $e){echo count($b),count($a);}"#,
        b"00",
    );
}
