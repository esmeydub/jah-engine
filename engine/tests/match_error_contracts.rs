use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error, Instruction},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn match_failure_is_catchable_and_uses_the_live_subject() {
    let source = br#"<?php
        function run(&$subject) {return match($subject){($subject=3)-1=>9};}
        $x=1;
        try { echo run($x); }
        catch (Exception) {echo "wrong";}
        catch (UnhandledMatchError $e) {echo $e->getMessage(),":",$x;}
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true);
        assert!(outcome.result.is_ok());
        assert!(fatal.is_none());
        assert_eq!(outcome.output, b"Unhandled match case 3:3");
    }
}

#[test]
fn match_error_formats_binary_strings_and_composite_types_without_recursing() {
    let source = br#"<?php
        class Example {}
        foreach (["a\x00\xFFabcdefghijklm", [99], new Example(), -0.0, null] as $v) {
            try {match($v){};}
            catch (Error $e) {echo $e->getMessage(),"\n";}
        }
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, _) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true);
        assert!(outcome.result.is_ok());
        assert_eq!(outcome.output, b"Unhandled match case 'a\\x00\\xFFabcdefghijkl...'\nUnhandled match case of type array\nUnhandled match case of type Example\nUnhandled match case -0.0\nUnhandled match case NULL\n");
    }
}

#[test]
fn unhandled_match_uses_fatal_output_in_the_compact_numeric_vm() {
    let source = b"<?php\necho 7;\nreturn match(true){};";
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true);
        assert_eq!(outcome.result.unwrap_err(), Error::UnhandledMatch);
        assert_eq!(outcome.output, b"7");
        assert_eq!(fatal.unwrap(), b"\nFatal error: Uncaught UnhandledMatchError: Unhandled match case true in /fixture.php:3\nStack trace:\n#0 {main}\n  thrown in /fixture.php on line 3\n");
    }
}

#[test]
fn invalid_match_subject_slot_is_rejected_even_after_a_return() {
    use php_rust_engine::{execution, Value};
    let program = [
        Instruction::Const { dst: 0, value: Value::Null },
        Instruction::Return { src: 0 },
        Instruction::MatchFailure { subject: 1 },
    ];
    assert_eq!(execution::execute(&program, 1, DEFAULT_LIMITS).unwrap_err(), Error::InvalidSlot);
}
