use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{execute, ArrayMode, Error, Instruction as I, ThrowableClass},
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
fn normal_and_caught_exits_both_run_finally_once() {
    output(br#"<?php
        try { echo "try:"; } catch (Throwable) { echo "wrong"; } finally { echo "finally:"; }
        try { throw new Exception("from catch"); }
        catch (Exception $e) { echo $e->getMessage(),":"; }
        finally { try {echo "inner:";} finally {echo "nested:";} }
        echo "end";
    "#, b"try:finally:from catch:inner:nested:end");
}

#[test]
fn pending_return_is_evaluated_before_finally_mutates_the_source() {
    output(br#"<?php
        function remember(&$a) { try { return $a; } finally { $a[]=9; echo "F:"; } }
        $a=[1]; $before=remember($a);
        echo count($before),":",$before[0],":",count($a),":",$a[1];
    "#, b"F:1:1:2:9");
}

#[test]
fn return_overrides_pending_throw_and_return_at_any_finally_depth() {
    output(br#"<?php
        function override() {
            try {throw new Exception("discard");}
            finally {try {return 1;} finally {return 2;}}
        }
        function replace() { try {return 3;} finally {return 4;} }
        echo override(),":",replace();
    "#, b"2:4");
}

#[test]
fn break_and_continue_cross_the_finally_regions_in_lexical_order() {
    output(br#"<?php
        $i=0;
        while ($i<3) {
            $i=$i+1;
            try {
                try {
                    echo $i;
                    if ($i===1) {continue;}
                    if ($i===2) {break;}
                } finally {echo "a";}
            } finally {echo "b";}
        }
        echo ":end";
    "#, b"1ab2ab:end");
}

#[test]
fn cancelled_multilevel_break_does_not_clear_live_foreach_snapshots() {
    output(br#"<?php
        foreach ([1,2] as $o) {
            foreach ([3,4] as $i) {
                try {
                    try {break 2;}
                    finally {throw new Exception;}
                } catch (Exception) {}
                echo $o,$i,":";
            }
        }
    "#, b"13:14:23:24:");
}

#[test]
fn pending_return_and_throw_remain_gc_roots_across_calls() {
    output(br#"<?php
        function pressure() {
            $i=0;
            while ($i<4200) {
                $unused=new Exception;
                $i=$i+1;
            }
        }
        function returned() {
            try {return [new Exception("returned")];}
            finally {pressure();}
        }
        function raised() {
            try {throw new Exception("raised", previous:new Exception("cause"));}
            finally {pressure();}
        }
        $list=returned(); $v=$list[0];
        echo $v->getMessage(),":";
        try {raised();}
        catch (Throwable $e) { echo $e->getMessage(),":",$e->getPrevious()->getMessage(); }
    "#, b"returned:raised:cause");
}

#[test]
fn a_locally_caught_exception_leaves_the_pending_exception_intact() {
    output(br#"<?php
        try {
            try {throw new Exception("pending");}
            finally {
                try {throw new Error("local");}
                catch (Throwable $e) {echo $e->getMessage(),":";}
                echo "F:";
            }
        } catch (Exception $e) {echo $e->getMessage(); var_dump($e->getPrevious());}
    "#, b"local:F:pendingNULL\n");
}

#[test]
fn replacing_an_exception_appends_disjoint_causes_and_avoids_cycles() {
    output(br#"<?php
        $old=new Exception("old");
        $tail=new Exception("tail");
        $new=new Error("new",previous:$tail);
        try {try {throw $old;} finally {throw $new;}}
        catch (Throwable $e) {
            var_dump($e === $new, $e->getPrevious() === $tail, $tail->getPrevious() === $old);
        }
        try {try {throw $new;} finally {throw $old;}}
        catch (Exception $e) {var_dump($e === $old, $e->getPrevious());}
        try {try {echo 1/0;} finally {echo 1%0;}}
        catch (DivisionByZeroError $e) {echo $e->getMessage(),":",$e->getPrevious()->getMessage();}
    "#, b"bool(true)\nbool(true)\nbool(true)\nbool(true)\nNULL\nModulo by zero:Division by zero");
}

#[test]
fn internal_limits_remain_terminal_and_uncaught_php_exceptions_run_finally() {
    let source = br#"<?php try {echo 'prefix'; throw new Exception('fail');} finally {echo ':finally';}"#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert_eq!(outcome.result.unwrap_err(), Error::UncaughtThrown(ThrowableClass::Exception));
        assert_eq!(outcome.output, b"prefix:finally");
    }
    let program = compile(b"<?php try {echo 'abc'; echo 'abcd';} finally {echo 'Z';}", DEFAULT_LIMITS).unwrap();
    let outcome = program.run_capturing_output(DEFAULT_LIMITS, 4, ArrayMode::Contiguous);
    assert_eq!(outcome.result.unwrap_err(), Error::Data(php_rust_engine::DataError::LimitExceeded));
    assert_eq!(outcome.output, b"abc");
}

#[test]
fn source_and_raw_ir_preflight_reject_illegal_edges() {
    for source in [
        b"<?php while (true) {try {} finally {break;}}".as_slice(),
        b"<?php while (true) {try {} finally {while (true) {continue 2;}}}",
    ] {
        let error = compile(source, DEFAULT_LIMITS).unwrap_err();
        assert_eq!(error.message, "jump out of a finally block is disallowed");
    }
    let code = |entry_jump, body, end| [
        I::Const { dst: 0, value: Value::Int(1) },
        I::Jump { target: entry_jump },
        I::FinallyRegion { entry: 4, finish: 5, protected_cleanup: vec![], handler_cleanup: vec![] },
        I::Leave { target: 6, cleanup: vec![] },
        body,
        I::FinallyEnd { region: end },
        I::Return { src: 0 },
    ];
    assert!(matches!(execute(&code(2,I::Jump { target: 5 },2),1,DEFAULT_LIMITS), Ok(Value::Int(1))));
    assert_eq!(execute(&code(4,I::Jump { target: 5 },2),1,DEFAULT_LIMITS).unwrap_err(), Error::InvalidTarget);
    assert_eq!(execute(&code(2,I::Jump { target: 6 },2),1,DEFAULT_LIMITS).unwrap_err(), Error::InvalidTarget);
    assert_eq!(execute(&code(2,I::Jump { target: 5 },1),1,DEFAULT_LIMITS).unwrap_err(), Error::InvalidProgram);
}
