use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{execute, ArrayMode, Error, Instruction},
    Value,
};

#[test]
fn intdiv_preserves_precision_and_evaluation_order() {
    let source = b"<?php
        function boundary($value=PHP_INT_MAX){return $value;}
        PHP_INT_MIN;
        $x=12;
        echo INTDIV($x, $x=3), ':', $x, ':';
        echo intdiv(num2: $x, num1: $x=12,), ':', $x, ':';
        echo intdiv(boundary(), 3), ':', intdiv(PHP_INT_MIN, PHP_INT_MIN), ':';
        echo intdiv(' -7e0 ', true), ':', intdiv(7.0, -3), ':', PHP_INT_SIZE;
    ";
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"4:3:4:12:3074457345618258602:1:-7:-2:8");
    }
}

#[test]
fn integer_division_faults_are_distinct_and_preserve_output() {
    let cases = [
        (b"<?php echo 'a'; intdiv(1, false); echo 'b';".as_slice(),
         Error::DivisionByZero, "DivisionByZeroError", "Division by zero"),
        (b"<?php echo 'a'; function compute(){return intdiv(PHP_INT_MIN,-1);} compute(); echo 'b';",
         Error::IntegerDivisionOverflow, "ArithmeticError", "Division of PHP_INT_MIN by -1 is not an integer"),
        (b"<?php echo 'a'; echo 1 % 0;",
         Error::ModuloByZero, "DivisionByZeroError", "Modulo by zero"),
        (b"<?php echo 'a'; echo 1 << -1;",
         Error::NegativeShift, "ArithmeticError", "Bit shift by negative number"),
    ];
    for (source, error, class, message) in cases {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
            let actual = outcome.result.unwrap_err();
            assert_eq!(outcome.output, b"a");
            assert_eq!(actual, error);
            let exception = actual.arithmetic_exception().unwrap();
            assert_eq!((exception.class, exception.message), (class, message));
        }
    }
    assert!(Error::StepLimit.arithmetic_exception().is_none());
    assert!(Error::UnsupportedOperands.arithmetic_exception().is_none());
}

#[test]
fn intdiv_checks_the_signature_and_the_supported_conversion_domain() {
    for source in [
        b"<?php intdiv(1);".as_slice(),
        b"<?php intdiv(1, 2, 3);",
        b"<?php intdiv(1, num1: 2);",
        b"<?php intdiv(num1: 1, 2);",
        b"<?php intdiv(NUM1: 1, num2: 2);",
        b"<?php function INTDIV($a, $b){}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
    // Since R34, undefined constant reads are valid syntax and raise a PHP
    // Error at execution, not a compiler rejection. Case is significant.
    let undefined = compile(b"<?php echo php_int_max;", DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let outcome = undefined.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert!(matches!(outcome.result, Err(Error::UncaughtThrown(_))), "{mode:?}");
        assert!(outcome.output.is_empty(), "{mode:?}");
    }
    for source in [
        b"<?php return intdiv(null, 1);".as_slice(),
        b"<?php return intdiv(1, 1.5);",
        b"<?php return intdiv('2x', 1);",
        b"<?php return intdiv('9223372036854775808', 1);",
        b"<?php return intdiv([], 1);",
    ] {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        assert_eq!(program.run(DEFAULT_LIMITS, OUTPUT_LIMIT).unwrap_err(), Error::UnsupportedOperands);
    }
}

#[test]
fn raw_intdiv_rejects_each_unreachable_invalid_operand() {
    for (dst, left, right) in [(1, 0, 0), (0, 1, 0), (0, 0, 1)] {
        let program = [
            Instruction::Const { dst: 0, value: Value::Int(1) },
            Instruction::Return { src: 0 },
            Instruction::IntDiv { dst, left, right },
        ];
        assert_eq!(execute(&program, 1, DEFAULT_LIMITS).unwrap_err(), Error::InvalidSlot);
    }
}

#[test]
fn intdiv_uses_the_cumulative_numeric_string_work_budget() {
    let padding = " ".repeat(16_384);
    let source = format!(
        "<?php $s='{padding}1'; $i=0; while($i<4096) {{ intdiv($s, 1); $i=$i+1; }}"
    );
    let program = compile(source.as_bytes(), DEFAULT_LIMITS).unwrap();
    assert_eq!(program.run(DEFAULT_LIMITS, OUTPUT_LIMIT).unwrap_err(), Error::ResourceLimit);
}

#[test]
fn intdiv_uses_normal_operand_validation_in_methods_and_reference_loops() {
    let cases = [
        (b"<?php class C { public function divide($a){return intdiv($a,3);} } $x=new C(); echo $x->divide(9);".as_slice(),
         b"3".as_slice()),
        (b"<?php $arr=[4,9]; foreach($arr as &$v){$v=intdiv($v,2);} echo $arr[0],':',$arr[1];",
         b"2:4"),
    ];
    for (source, expected) in cases {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
            assert_eq!(output, expected);
        }
    }
}
