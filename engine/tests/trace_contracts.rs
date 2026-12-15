use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error, ThrowableClass},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
const FILE: &[u8] = b"/fixture.php";

#[test]
fn rethrow_keeps_the_creation_site_and_original_stack() {
    let program = compile(b"<?php\nfunction Make($n) {\n return new Exception('created');\n}\n$e=make(7);\nthrow $e;", DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, FILE, true);
        assert_eq!(outcome.result.unwrap_err(), Error::UncaughtThrown(ThrowableClass::Exception));
        assert!(outcome.output.is_empty());
        assert_eq!(fatal.unwrap(), b"\nFatal error: Uncaught Exception: created in /fixture.php:3\nStack trace:\n#0 /fixture.php(5): Make(7)\n#1 {main}\n  thrown in /fixture.php on line 3\n");
    }
}

#[test]
fn fatal_on_the_numeric_route_keeps_the_emitted_prefix() {
    let program = compile(b"<?php\necho 7;\necho 1 /\n 0;", DEFAULT_LIMITS).unwrap();
    let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, MODES[0], FILE, true);
    assert_eq!(outcome.result.unwrap_err(), Error::DivisionByZero);
    assert_eq!(outcome.output, b"7");
    assert_eq!(fatal.unwrap(), b"\nFatal error: Uncaught DivisionByZeroError: Division by zero in /fixture.php:4\nStack trace:\n#0 {main}\n  thrown in /fixture.php on line 4\n");
    let (_, legacy) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, MODES[0], FILE, false);
    assert!(legacy.is_none());
}

#[test]
fn traces_snapshot_current_parameter_values_and_supplied_argument_count() {
    let code = b"<?php\nfunction F($value,&$alias,$default=19){\n $value='changed'; $alias='seen'; return new Exception;\n}\n$r='before'; $e=f('old',$r); $r='after';\necho $e->getTraceAsString();";
    let program = compile(code, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, FILE, true);
        assert!(outcome.result.is_ok());
        assert!(fatal.is_none());
        assert_eq!(outcome.output, b"#0 /fixture.php(5): F('changed', 'seen')\n#1 {main}");
    }
}

#[test]
fn string_conversion_preserves_message_and_path_bytes() {
    let code = b"<?php\n$e=new Exception(\"A\\0B\\xFF\");\necho (string)$e; echo '|'.$e; echo '|',$e->__toString();";
    let program = compile(code, DEFAULT_LIMITS).unwrap();
    let (outcome, _) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, MODES[0], b"/\xff.php", false);
    let text = b"Exception: A\0B\xff in /\xff.php:2\nStack trace:\n#0 {main}";
    assert!(outcome.result.is_ok());
    assert_eq!(outcome.output, [text.as_slice(), b"|", text, b"|", text].concat());
}

#[test]
fn fatal_walks_the_cause_chain_oldest_first_and_uses_the_newest_origin() {
    let program = compile(b"<?php\n$earlier=new Error('old');\nthrow new Exception(previous:$earlier);", DEFAULT_LIMITS).unwrap();
    let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, MODES[0], FILE, true);
    assert_eq!(outcome.result.unwrap_err(), Error::UncaughtThrown(ThrowableClass::Exception));
    assert_eq!(fatal.unwrap(), b"\nFatal error: Uncaught Error: old in /fixture.php:2\nStack trace:\n#0 {main}\n\nNext Exception in /fixture.php:3\nStack trace:\n#0 {main}\n  thrown in /fixture.php on line 3\n");
}

#[test]
fn intdiv_adds_its_native_frame_and_keeps_original_arguments() {
    let src = br#"<?php
    try {
        intdiv(
          '8.0', false
        );
    } catch (Throwable $e) {
        echo $e->getFile(), ':', $e->getLine(), '|', $e->getTraceAsString();
    }"#;
    let program = compile(src, DEFAULT_LIMITS).unwrap();
    let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, MODES[0], FILE, true);
    assert!(outcome.result.is_ok());
    assert!(fatal.is_none());
    assert_eq!(outcome.output, b"/fixture.php:3|#0 /fixture.php(3): intdiv('8.0', false)\n#1 {main}");
}

#[test]
fn relocated_call_pcs_preserve_the_source_line_after_ownership_lowering() {
    let code = b"<?php\nfunction f($v){throw new Exception; }\n$a=count([1]);\n$b=count([2]);\nf($a+$b);";
    let program = compile(code, DEFAULT_LIMITS).unwrap();
    let (_, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, MODES[0], FILE, true);
    let frame = b"#0 /fixture.php(5): f(2)";
    assert!(fatal.unwrap().windows(frame.len()).any(|part| part == frame));
}

#[test]
fn oversized_exception_text_does_not_publish_partial_echo_output() {
    let program = compile(b"<?php echo 'OK'; echo new Exception('oversized');", DEFAULT_LIMITS).unwrap();
    let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, 8, MODES[0], FILE, true);
    assert_eq!(outcome.result.unwrap_err(), Error::Data(php_rust_engine::DataError::LimitExceeded));
    assert_eq!(outcome.output, b"OK");
    assert!(fatal.is_none());
}
