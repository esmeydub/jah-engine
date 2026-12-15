#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile_with_php_diagnostics, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error}, ini::Settings, DataError,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn ordinary_reads_warn_at_their_position_without_mutating_their_sources() {
    let src = br#"<?php
        $a = ["key" => 4];
        $shared = $a;
        $s = "abc";
        echo "start";
        var_dump($missing, $a["010"], $s[-4], $a[9]);
        $a["key"] = 6;
        echo $shared["key"], "|", $s;
    "#;
    let program = compile_with_php_diagnostics(src, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (result, fatal) = program.run_with_settings(
            DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"contract.php", true, Some(Settings::displayed()),
        );
        assert!(result.result.is_ok());
        assert!(fatal.is_none());
        let expected = concat!(
            "start\nWarning: Undefined variable $missing in contract.php on line 6\n",
            "\nWarning: Undefined array key \"010\" in contract.php on line 6\n",
            "\nWarning: Uninitialized string offset -4 in contract.php on line 6\n",
            "\nWarning: Undefined array key 9 in contract.php on line 6\n",
            "NULL\nNULL\nstring(0) \"\"\nNULL\n4|abc",
        );
        assert_eq!(result.output, expected.as_bytes());
    }
}

#[test]
fn warnings_are_atomic_at_the_output_limit_and_quiet_reads_stay_quiet() {
    let src = b"<?php $a = []; echo isset($a[2]), empty($a[3]), $a[4] ?? 8; echo $a[5];";
    let program = compile_with_php_diagnostics(src, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (result, _) = program.run_with_settings(
            DEFAULT_LIMITS, 8, mode, b"contract.php", true, Some(Settings::displayed()),
        );
        assert_eq!(result.result.unwrap_err(), Error::Data(DataError::LimitExceeded));
        assert_eq!(result.output, b"18");
    }
}

#[test]
fn ini_mask_applies_in_the_numeric_specialization_and_to_actual_access_results() {
    let program = compile_with_php_diagnostics(b"<?php echo 3 + $unused, 7;", DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let mut silent = Settings::displayed();
        silent.apply("error_reporting=0").unwrap();
        let (result, _) = program.run_with_settings(
            DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"numeric.php", true, Some(silent),
        );
        assert!(result.result.is_ok());
        assert_eq!(result.output, b"37");
        let legacy = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err();
        assert_eq!(legacy, Error::UndefinedSlot);
    }
}

#[test]
fn ini_parser_enforces_supported_settings_and_last_assignment_wins() {
    let mut settings = Settings::displayed();
    settings.apply(" error_reporting = 1 ").unwrap();
    assert!(!settings.displays(Settings::E_WARNING));
    assert!(settings.displays(Settings::E_ERROR));
    settings.apply("error_reporting=E_ALL").unwrap();
    settings.apply("display_errors=Off").unwrap();
    assert!(!settings.displays(Settings::E_WARNING));
    assert!(settings.apply("display_errors=stderr").is_err());
    assert!(settings.apply("memory_limit=40M").is_err());
    settings.apply("display_errors=On").unwrap();
    assert!(settings.displays(Settings::E_WARNING));
}

#[test]
fn numeric_profiles_keep_their_own_read_policy_at_the_same_instruction() {
    let source = b"<?php echo 1;\nfor ($i = 0; $i < 2; ++$i) { echo 10 + $missing; }\necho 3;";
    let program = compile_with_php_diagnostics(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (visible, _) = program.run_with_settings(
            DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"numeric.php", true, Some(Settings::displayed()),
        );
        assert!(visible.result.is_ok());
        assert_eq!(visible.output, concat!(
            "1\nWarning: Undefined variable $missing in numeric.php on line 2\n",
            "10\nWarning: Undefined variable $missing in numeric.php on line 2\n103",
        ).as_bytes());
        let mut silent = Settings::displayed();
        silent.apply("display_errors=0").unwrap();
        let (hidden, _) = program.run_with_settings(
            DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"numeric.php", true, Some(silent),
        );
        assert!(hidden.result.is_ok());
        assert_eq!(hidden.output, b"110103");
        let strict = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert_eq!(strict.result.unwrap_err(), Error::UndefinedSlot);
        assert_eq!(strict.output, b"1");
    }
}

#[test]
fn one_byte_results_shared_by_quiet_and_ordinary_reads_detach_on_mutation() {
    let source = b"<?php $s = 'axa'; $first = $s[0]; $second = $s[2] ?? ''; $first[0] = 'Q'; echo $first, $second, $s;";
    let program = compile_with_php_diagnostics(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (result, _) = program.run_with_settings(
            DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"offset.php", true, Some(Settings::displayed()),
        );
        assert!(result.result.is_ok());
        assert_eq!(result.output, b"Qaaxa");
    }
}

#[test]
fn fused_comparison_preserves_original_fuel_and_separate_branch_entry() {
    use php_rust_engine::{execution::{execute, Instruction as I, Limits, Op}, Value};

    for (left, right, expect, fuel) in [(1, 2, true, 6), (2, 1, false, 5)] {
        let code = [
            I::Const { dst: 0, value: Value::Int(left) },
            I::Const { dst: 1, value: Value::Int(right) },
            I::Binary { dst: 2, op: Op::Less, left: 0, right: 1 },
            I::JumpIfFalse { src: 2, target: 6 },
            I::Jump { target: 5 },
            I::Return { src: 2 },
            I::Return { src: 2 },
        ];
        assert_eq!(execute(&code, 3, Limits { steps: fuel - 1, ..DEFAULT_LIMITS }).unwrap_err(), Error::StepLimit);
        assert!(matches!(execute(&code, 3, Limits { steps: fuel, ..DEFAULT_LIMITS }).unwrap(), Value::Bool(actual) if actual == expect));
    }

    let code = [
        I::Const { dst: 0, value: Value::Bool(false) },
        I::Jump { target: 3 },
        I::Binary { dst: 0, op: Op::Less, left: 0, right: 0 },
        I::JumpIfFalse { src: 0, target: 5 },
        I::Return { src: 0 },
        I::Return { src: 0 },
    ];
    assert!(matches!(execute(&code, 1, Limits { steps: 4, ..DEFAULT_LIMITS }).unwrap(), Value::Bool(false)));
}
