use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{self, ArrayMode, Error, Instruction, ThrowableClass},
    Value,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

fn output(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert!(outcome.result.is_ok(), "{:?}", outcome.result);
        assert_eq!(outcome.output, expected);
    }
}

#[test]
fn rethrow_preserves_identity_across_handler_cleanup_and_call_frames() {
    output(br#"<?php
        function fail(&$target) {
            $target=99;
            throw new \Exception("high\0byte", -17, new Error("first"));
        }
        function outer(&$target) { fail($target); }
        $v=0; $value=&$v; $caught=null; $alias=&$caught;
        try {try {outer($value);} catch (Exception $e) {$saved=$e; throw $e;}}
        catch (Throwable $caught) {
            var_dump($saved === $caught, $alias === $caught);
            echo $caught->getMessage(), ':', $caught->getCode(), ':', $v, ':',
                 $caught->getPrevious()->getMessage();
        }
    "#, b"bool(true)\nbool(true)\nhigh\0byte:-17:99:first");
}

#[test]
fn previous_is_a_strong_heap_edge_even_with_no_other_root() {
    output(br#"<?php
        function wrap() {return new Exception("outer", previous: new Error("anchor", 45));}
        $top=wrap();
        $i=0;
        while ($i<5000) { $garbage=new Exception("discarded"); $i=$i+1; }
        try {throw $top;} catch (Throwable $current) {
            echo $current->getPrevious()->getCode(), ':', $current->getPrevious()->getMessage();
        }
    "#, b"45:anchor");
}

#[test]
fn implicit_errors_can_be_rethrown_as_the_original_object() {
    output(br#"<?php
        try {
            try {echo 1%0;} catch (ArithmeticError $e) {$saved=$e; throw $e;}
        } catch (DivisionByZeroError $again) {
            var_dump($saved === $again, $again->getCode(), $again->getPrevious());
            echo $again->getMessage();
        }
    "#, b"bool(true)\nint(0)\nNULL\nModulo by zero");
}

#[test]
fn invalid_throw_operand_raises_the_correct_php_error_class() {
    output(br#"<?php
        try {throw 7;} catch (Exception) {echo "wrong";}
        catch (Error $e) {echo $e->getMessage(), ":";}
        try {throw new stdClass();} catch (TypeError) {echo "wrong";}
        catch (Throwable $e) {echo $e->getMessage();}
    "#, b"Can only throw objects:Cannot throw objects that do not implement Throwable");
}

#[test]
fn throw_is_an_expression_with_php_precedence_and_no_normal_successor() {
    output(br#"<?php
        $target = 0;
        try {$target = true || throw new Exception("wrong");}
        catch (Exception) {echo "wrong";}
        var_dump($target);
        try {$target = null ?? throw new Exception("coalesce");}
        catch (Exception $e) {echo $e->getMessage(), ":";}
        try {throw true ? new Exception("first") : new Exception("wrong");}
        catch (Exception $e) {echo $e->getMessage(), ":";}
        try {throw $obj = new Exception("created");}
        catch (Exception $e) {var_dump($obj === $e, $target);}
        try {throw $obj or false;}
        catch (Throwable $e) {echo $e->getMessage();}
    "#, b"bool(true)\ncoalesce:first:bool(true)\nbool(true)\nCan only throw objects");
}

#[test]
fn named_constructor_arguments_are_evaluated_once_in_source_order() {
    output(br#"<?php
        $n=8;
        try {throw new Error(code: $n, message: $n=3, previous: new Exception);}
        catch (Exception) {echo "wrong";}
        catch (Error $e) {
            echo $n, ":", $e->getCode(), ":", $e->getMessage(), ":";
            var_dump($e->getPrevious()->getMessage());
        }
        try {throw new TypeError("typed");} catch (ArithmeticError) {echo "wrong";}
        catch (Error $e) {echo $e->getMessage();}
    "#, b"3:8:3:string(0) \"\"\ntyped");
}

#[test]
fn uncaught_explicit_throw_preserves_output_without_escaping_heap_identity() {
    let cases = [
        (b"<?php echo 'prefix'; throw new Exception('failure'); echo 'wrong';".as_slice(),
         Error::UncaughtThrown(ThrowableClass::Exception)),
        (b"<?php echo 'prefix'; throw []; echo 'wrong';", Error::ThrowNonObject),
        (b"<?php echo 'prefix'; throw new stdClass(); echo 'wrong';", Error::ThrowNonThrowable),
    ];
    for (source, terminal) in cases {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in MODES {
            let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
            assert_eq!(outcome.result.unwrap_err(), terminal);
            assert_eq!(outcome.output, b"prefix");
        }
    }
}

#[test]
fn invalid_throw_and_constructor_slots_are_rejected_even_in_dead_ir() {
    let preparations = [
        Instruction::ThrowableNew { dst: 0, class: ThrowableClass::Error, args: [Some(1), None, None] },
        Instruction::ThrowableNew { dst: 0, class: ThrowableClass::Exception, args: [None, Some(1), None] },
        Instruction::ThrowableNew { dst: 0, class: ThrowableClass::TypeError, args: [None, None, Some(1)] },
        Instruction::ThrowableNew { dst: 1, class: ThrowableClass::DivisionByZeroError, args: [None; 3] },
        Instruction::Throw { src: 1 },
    ];
    for preparation in preparations {
        let code = [
            Instruction::Const { dst: 0, value: Value::Int(1) },
            Instruction::Return { src: 0 },
            preparation,
        ];
        assert_eq!(execution::execute(&code, 1, DEFAULT_LIMITS).unwrap_err(), Error::InvalidSlot);
    }
}

#[test]
fn constructor_keeps_implicit_diagnostics_outside_the_verified_domain() {
    for source in [
        b"<?php new Exception(null);".as_slice(),
        b"<?php new Exception(code: 3.5);",
        b"<?php new Exception(previous: new stdClass());",
    ] {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        assert_eq!(program.run(DEFAULT_LIMITS, OUTPUT_LIMIT).unwrap_err(), Error::UnsupportedOperands);
    }
    for source in [
        b"<?php new Error(1, code: 2, code: 3);".as_slice(),
        b"<?php new Exception(unknown: 1);",
        b"<?php new Exception(code: 1, 'not positional');",
        b"<?php class Exception {}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
}
