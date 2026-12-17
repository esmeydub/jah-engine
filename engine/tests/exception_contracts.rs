use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{self, ArrayMode, CatchClause, CatchTypes, Error, Instruction as I},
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
fn catch_selects_first_matching_type_and_skips_handlers_on_success() {
    output(br#"<?php
        try {echo "normal:";} catch (Throwable) {echo "wrong";}
        try {echo 1/0;}
        catch (Exception) {echo "wrong";}
        catch (Unknown | \aRiThMeTiCeRrOr $e) {echo $e->getMessage(),":";}
        catch (DivisionByZeroError) {echo "wrong";}
        try {echo intdiv(PHP_INT_MIN,-1);}
        catch (DivisionByZeroError) {echo "wrong";}
        catch (Throwable $e) {echo $e->getMessage();}
    "#, b"normal:Division by zero:Division of PHP_INT_MIN by -1 is not an integer");
}

#[test]
fn exceptions_in_a_handler_only_search_enclosing_protected_regions() {
    output(br#"<?php
        try {try {echo 1%0;} catch (TypeError) {echo "wrong";}}
        catch (Error $e) {echo $e->getMessage(),":";}
        try {
            try {echo 1/0;}
            catch (Error) {echo "inner:"; echo 1<<-1;}
            catch (ArithmeticError) {echo "wrong";}
        } catch (ArithmeticError $e) {echo $e->getMessage();}
    "#, b"Modulo by zero:inner:Bit shift by negative number");
}

#[test]
fn jumps_and_returns_do_not_leave_stale_handlers() {
    output(br#"<?php
        function answer() {
            try {return 42;} catch (Error) {return 0;}
        }
        $i=0;
        while ($i<4) {
            $i=$i+1;
            try {
                if ($i===1) {continue;}
                if ($i===3) {break;}
                echo 1/0;
            } catch (Error) {echo $i,":";}
        }
        echo $i,":",answer();
    "#, b"2:3:42");
    let program = compile(br#"<?php
        while (true) {try {break;} catch (Error) {echo "wrong";}}
        echo "after"; echo 1/0;
    "#, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert_eq!(outcome.result.unwrap_err(), Error::DivisionByZero);
        assert_eq!(outcome.output, b"after");
    }
}

#[test]
fn unwind_releases_callee_frames_and_keeps_named_references() {
    output(br#"<?php
        function fail(&$x,$depth) {
            if ($depth>0) { fail($x,$depth-1); return 0; }
            $x=11; echo "callee:"; return 1/0;
        }
        function wrap(&$x) {return fail($x,3);}
        $x=4; $a=&$x; $result=55;
        try {$result=wrap($x);} catch (Error $e) {echo $a,":",$result,":",$e->getMessage(),":";}
        $a=18;
        try {$result=wrap($a);} catch (Throwable) {echo $x,":",$result;}
    "#, b"callee:11:55:Division by zero:callee:11:55");
}

#[test]
fn catch_binding_uses_object_identity_and_assignment_through_an_alias() {
    output(br#"<?php
        $e=null; $same=&$e;
        try {echo 1/0;} catch (Error $e) {$saved=$e;}
        try {echo 1%0;} catch (Error $e) {
            echo $saved === $e,":",$same === $e,":",$same->getMessage(),":",$saved->GETMESSAGE();
        }
    "#, b":1:Modulo by zero:Division by zero");
}

#[test]
fn exception_message_and_user_method_dispatch_share_receiver_resolution() {
    output(br#"<?php
        class Message {public function getMessage($x) {return $x;}}
        $object=new Message();
        try {echo 1/0;} catch (Error $e) {echo $e->getMessage(),":";}
        echo $object->getMessage(42);
    "#, b"Division by zero:42");
}

#[test]
fn allocation_pressure_keeps_exception_objects_reachable() {
    output(br#"<?php
        try {echo 1/0;} catch (Error $e) {$first=$e;}
        $i=0;
        while ($i<4200) {
            try {echo 1%0;} catch (Error $e) {}
            $i=$i+1;
        }
        echo $first->getMessage(),":",$e->getMessage();
    "#, b"Division by zero:Modulo by zero");
}

#[test]
fn internal_limits_and_other_engine_errors_are_terminal() {
    for (source, limit, error) in [
        (b"<?php try {echo 'ab'; echo 'cd';} catch (Throwable) {echo 'X';}".as_slice(),
         3, Error::Data(php_rust_engine::DataError::LimitExceeded)),
        (b"<?php try {echo 'ab'; echo [] . 1;} catch (Throwable) {echo 'X';}",
         OUTPUT_LIMIT, Error::UnsupportedValue),
    ] {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in MODES {
            let outcome = program.run_capturing_output(DEFAULT_LIMITS, limit, mode);
            assert_eq!(outcome.result.unwrap_err(), error);
            assert_eq!(outcome.output, b"ab");
        }
    }
    let program = compile(b"<?php try {while (true) {}} catch (Throwable) {echo 'X';}", DEFAULT_LIMITS).unwrap();
    let mut limits = DEFAULT_LIMITS;
    limits.steps = 100;
    assert_eq!(program.run(limits, OUTPUT_LIMIT).unwrap_err(), Error::StepLimit);
}

#[test]
fn raw_ir_rejects_illegal_catch_entry_and_invalid_metadata() {
    let checked = |protected_end, jump, target, binding, cleanup| {
        execution::execute(&[
            I::Const { dst: 0, value: Value::Int(5) },
            I::Jump { target: jump },
            I::TryRegion { protected_end, after: 6, cleanup, catches: vec![
                CatchClause { types: CatchTypes::ARITHMETIC, target, binding },
            ] },
            I::Jump { target: 6 },
            I::Emit { src: 0 },
            I::Jump { target: 6 },
            I::Return { src: 0 },
        ], 2, DEFAULT_LIMITS)
    };
    assert!(matches!(checked(3, 2, 4, None, vec![]).unwrap(), Value::Int(5)));
    assert_eq!(checked(3, 4, 4, None, vec![]).unwrap_err(), Error::InvalidTarget);
    assert_eq!(checked(3, 2, 4, Some(2), vec![]).unwrap_err(), Error::InvalidSlot);
    assert_eq!(checked(3, 2, 4, None, vec![2]).unwrap_err(), Error::InvalidSlot);
    assert_eq!(checked(1, 2, 4, None, vec![]).unwrap_err(), Error::InvalidTarget);
    assert_eq!(checked(3, 2, 4, None, vec![0,0]).unwrap_err(), Error::InvalidProgram);
}

#[test]
fn malformed_regions_and_closed_domains_are_rejected() {
    output(b"<?php class C {public function f(){try {} catch (Throwable $e) {}}}$c=new C;$c->f();",b"");
    for source in [
        b"<?php try {} finally".as_slice(),
        b"<?php try {} catch (Error|) {}",
        b"<?php try {} catch (Error) {} finally {} finally {}",
        b"<?php class C {public function f(){try {} catch (Throwable $this) {}}}",
        b"<?php $a=[1]; try {foreach ($a as &$v) { echo 1/0; }} catch (Error) {}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
}
