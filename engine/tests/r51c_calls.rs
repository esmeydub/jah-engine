#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS},
    execution::{execute_module, ArrayMode, Error, Function, Instruction as I, Op},
    Value,
};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

fn output(src: &[u8], expected: &[u8]) {
    let program = compile(src, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, bytes) = program
            .run_with_array_mode(DEFAULT_LIMITS, expected.len(), mode)
            .unwrap();
        assert_eq!(bytes, expected);
    }
}
#[test]
fn repeated_frames_with_distinct_shapes() {
    output(b"<?php function a($n){$v=$n*3;return $v+1;} function b($x,$y){return $x-$y;} $s=0;for($i=0;$i<4;$i++){ $s+=b(a($i),1); }echo $s;",b"18");
}
#[test]
fn zero_arguments_and_implicit_return() {
    output(
        b"<?php function a(){return 9;} function b(){} echo a(),b(),a();",
        b"99",
    );
}
#[test]
fn reordered_arguments_and_defaults() {
    output(
        b"<?php function sub($a,$b=3){return $a-$b;}echo sub(b:2,a:9),sub(8);",
        b"75",
    );
}
#[test]
fn overflow_keeps_float_semantics() {
    let p = compile(
        b"<?php function twice($n){return $n*2;} return twice(9223372036854775807);",
        DEFAULT_LIMITS,
    )
    .unwrap();
    for m in MODES {
        let (v, _) = p.run_with_array_mode(DEFAULT_LIMITS, 0, m).unwrap();
        assert!(matches!(v,Value::Float(x) if x==2.0*i64::MAX as f64));
    }
}
#[test]
fn no_lost_or_extra_steps() {
    let main = [
        I::Const {
            dst: 0,
            value: Value::Int(4),
        },
        I::Call {
            dst: 0,
            function: 0,
            args: vec![0],
        },
        I::Return { src: 0 },
    ];
    let funcs = [Function {
        params: 1,
        slots: 2,
        ref_mask: 0,
        code: vec![
            I::Const {
                dst: 1,
                value: Value::Int(2),
            },
            I::Binary {
                dst: 0,
                op: Op::Add,
                left: 0,
                right: 1,
            },
            I::Return { src: 0 },
        ],
    }];
    for m in MODES {
        for n in 0..=6 {
            let mut limits = DEFAULT_LIMITS;
            limits.steps = n;
            let result = execute_module(&main, 1, &funcs, limits, 0, m);
            if n < 6 {
                assert_eq!(result.unwrap_err(), Error::StepLimit)
            } else {
                assert!(matches!(result, Ok((Value::Int(6), _))))
            }
        }
    }
}
#[test]
fn undefined_local_cannot_see_previous_invocation() {
    let p=compile(b"<?php function setLocal($x){$a=9;return $a;}function missing($x){return $a;}setLocal(1);return missing(2);",DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        assert_eq!(
            p.run_with_array_mode(DEFAULT_LIMITS, 10, mode).unwrap_err(),
            Error::UndefinedSlot
        );
    }
}
#[test]
fn ordinary_frames_preserve_reference_writes() {
    output(
        b"<?php function update(&$x){$x+=3;return $x;}$v=1;echo update($v),$v;",
        b"44",
    );
}
#[test]
fn output_limit_is_shared() {
    let p = compile(
        b"<?php function id($x){return $x;} echo id(91);echo id(32);",
        DEFAULT_LIMITS,
    )
    .unwrap();
    for mode in MODES {
        let o = p.run_capturing_output(DEFAULT_LIMITS, 3, mode);
        assert!(o.result.is_err());
        assert_eq!(o.output, b"91");
    }
}
