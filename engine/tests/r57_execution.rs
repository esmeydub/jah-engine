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
fn debug_view_is_ephemeral() {
    outputs("<?php class A{public $x=9;function __debugInfo(){return ['y'=>$this->x];}}$a=new A;var_dump($a);echo $a->x;",b"object(A)#1 (1) {\n  [\"y\"]=>\n  int(9)\n}\n9");
}
#[test]
fn debug_view_null_and_order() {
    outputs(
        "<?php class A{function __debugInfo(){echo 'hook';return null;}}var_dump(3,new A,false);",
        b"int(3)\nhookobject(A)#1 (0) {\n}\nbool(false)\n",
    );
}
#[test]
fn addition_preserves_budget_and_fallback() {
    use php_rust_engine::{
        execution::{execute, Error, Instruction::*, Op},
        Value,
    };
    let run = |x, steps| {
        let mut limits = DEFAULT_LIMITS;
        limits.steps = steps;
        execute(
            &[
                Const { dst: 0, value: x },
                Const {
                    dst: 1,
                    value: Value::Int(1),
                },
                Binary {
                    dst: 0,
                    left: 0,
                    right: 1,
                    op: Op::Add,
                },
                Jump { target: 4 },
                Return { src: 0 },
            ],
            2,
            limits,
        )
    };
    assert!(matches!(run(Value::Int(7), 4), Err(Error::StepLimit)));
    assert!(matches!(run(Value::Int(7), 5), Ok(Value::Int(8))));
    assert!(matches!(run(Value::Int(i64::MAX), 5), Ok(Value::Float(_))));
    assert!(matches!(run(Value::Float(2.5),5),Ok(Value::Float(x)) if x==3.5));
}
