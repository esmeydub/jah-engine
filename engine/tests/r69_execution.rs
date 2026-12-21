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
fn nested() {
    outputs(
        r#"<?php function a($x){return $x+2;}function b($x){return a(a($x))*2;}echo b(4),b(1);"#,
        b"1610",
    );
}

#[test]
fn chain() {
    outputs(
        r#"<?php function a($x){return $x*3;}function b($x){return a($x);}function c($x){return b($x)+1;}echo c(7);"#,
        b"22",
    );
}

#[test]
fn snapshot() {
    outputs(
        r#"<?php function a($x){$x++;return $x;}function b($x){return a($x)+$x;}echo b(6);"#,
        b"13",
    );
}

#[test]
fn ref_update() {
    outputs(
        r#"<?php function a(&$x){$x++;return $x;} $x=4;echo a($x),$x,a($x),$x;"#,
        b"5566",
    );
}

#[test]
fn ref_nested() {
    outputs(
        r#"<?php function a($x){return $x*2;}function b(&$x){$x=a($x);return $x+1;}$x=3;echo b($x),$x;"#,
        b"76",
    );
}

#[test]
fn ref_same() {
    outputs(
        r#"<?php function f(&$x,&$y){$x++;$y+=2;}$x=1;f($x,$x);echo $x;"#,
        b"4",
    );
}

#[test]
fn alias() {
    outputs(
        r#"<?php function f(&$x){$x++;}$x=5;$y=&$x;f($x);echo $y;"#,
        b"6",
    );
}

#[test]
fn two() {
    outputs(
        r#"<?php function f(&$x){$x++;}$x=4;$y=7;f($x);f($y);echo $x,$y;"#,
        b"58",
    );
}

#[test]
fn loop_ref() {
    outputs(
        r#"<?php function f(&$x){$x+=2;}$x=3;for($i=0;$i<30;$i++){f($x);}echo $x;"#,
        b"63",
    );
}

#[test]
fn frame() {
    outputs(
        r#"<?php function a($x){return $x+1;}function b($x){return a($x);} $s=0;for($i=0;$i<1000;$i++){$s+=b($i);}echo $s;"#,
        b"500500",
    );
}

#[test]
fn recursive() {
    outputs(
        r#"<?php function a($x){if($x<2){return 1;}return $x*a($x-1);}echo a(5);"#,
        b"120",
    );
}

#[test]
fn call_strlen() {
    outputs(r#"<?php $f="strlen";echo $f("abc");"#, b"3");
}

#[test]
fn call_count() {
    outputs(r#"<?php $f="count";echo $f([2,3]);"#, b"2");
}

#[test]
fn call_type() {
    outputs(r#"<?php $f="is_int";echo (int)$f(42);"#, b"1");
}

#[test]
fn call_upper() {
    outputs(r#"<?php $f="strtoupper";echo $f("aBc");"#, b"ABC");
}

#[test]
fn methods() {
    outputs(
        r#"<?php class A{public function x(){} private function y(){}}$m=get_class_methods("A");echo count($m),$m[0];"#,
        b"1x",
    );
}

#[test]
fn methods_order() {
    outputs(
        r#"<?php class A{function a(){}function b(){}}class B extends A{function c(){}function a(){}}$m=get_class_methods(new B);echo $m[0],$m[1],$m[2];"#,
        b"cab",
    );
}

#[test]
fn interface_names() {
    outputs(
        r#"<?php interface A{function a();function b();}$m=get_class_methods("A");echo $m[0],$m[1];"#,
        b"ab",
    );
}

#[test]
fn exact_step_boundary() {
    use php_rust_engine::{
        execution::{execute_module, Error, Function, Instruction as I, Limits},
        Value,
    };
    let main = [
        I::Const {
            dst: 0,
            value: Value::Int(8),
        },
        I::Call {
            dst: 1,
            function: 1,
            args: vec![0],
        },
        I::Return { src: 1 },
    ];
    let fs = [
        Function {
            params: 1,
            slots: 1,
            ref_mask: 0,
            code: vec![I::Return { src: 0 }],
        },
        Function {
            params: 1,
            slots: 2,
            ref_mask: 0,
            code: vec![
                I::Call {
                    dst: 1,
                    function: 0,
                    args: vec![0],
                },
                I::Return { src: 1 },
            ],
        },
    ];
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let run = |steps| {
            execute_module(
                &main,
                2,
                &fs,
                Limits {
                    slots: 32,
                    instructions: 64,
                    steps,
                    string_bytes: 256,
                },
                256,
                mode,
            )
        };
        assert!(matches!(run(5), Err(Error::StepLimit)));
        assert!(matches!(run(6), Ok((Value::Int(8), _))));
    }
}

#[test]
fn sequential_nested_frames() {
    outputs(
        r#"<?php function f($x){if($x>0){return $x;}return 0;}function g($x){return f($x)+f($x-1);}echo g(5),g(0),g(3);"#,
        b"905",
    );
}
