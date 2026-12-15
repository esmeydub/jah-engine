#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, compile_with_php_diagnostics, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{execute, ArrayMode, Error, Instruction as I}, ini::Settings, Value};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(actual, expected, "{mode:?}");
    }
}
macro_rules! fixture {
    ($name:ident, $file:literal) => {
        #[test] fn $name() {
            check(include_bytes!(concat!("../fixtures/r26/", $file, ".php")),
                  include_bytes!(concat!("../fixtures/r26/", $file, ".expected")));
        }
    };
}
fixture!(positional_holes_and_trailing_comma, "positional");
fixture!(explicit_binary_and_integer_keys, "keyed");
fixture!(nested_patterns, "nested");
fixture!(source_overlap_and_assignment_result, "overlap");
fixture!(ordinary_alias_destinations, "aliases");
fixture!(indexed_property_and_append_destinations, "targets");
fixture!(rhs_keys_and_targets_execute_once_in_order, "order");
fixture!(scalars_are_not_ordinary_string_offsets, "scalars");
fixture!(chained_assignment_results, "chained");
fixture!(function_frames_and_returned_arrays, "frames");
fixture!(nested_array_values_preserve_cow, "cow");
fixture!(branch_loop_and_namespace, "branch_namespace");
fixture!(foreach_patterns_and_key_publication, "foreach");

#[test]
fn missing_keys_warn_and_yield_null_with_php_settings() {
    let source = b"<?php\n[\n $a,\n $b,\n $c\n] = [1];\nvar_dump($a,$b,$c);";
    let p = compile_with_php_diagnostics(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = p.run_with_settings(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"contract.php", true, Some(Settings::displayed()));
        assert!(outcome.result.is_ok());
        assert!(fatal.is_none());
        assert_eq!(outcome.output, b"\nWarning: Undefined array key 1 in contract.php on line 3\n\nWarning: Undefined array key 2 in contract.php on line 4\nint(1)\nNULL\nNULL\n");
        let mut settings = Settings::displayed();
        settings.apply("display_errors=0").unwrap();
        let (quiet, _) = p.run_with_settings(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"contract.php", true, Some(settings));
        assert!(quiet.result.is_ok());
        assert_eq!(quiet.output,b"int(1)\nNULL\nNULL\n");
    }
}

#[test]
fn invalid_grammar_and_reference_boundaries_remain_explicit() {
    for source in [
        b"<?php []=[1];".as_slice(),
        b"<?php list(,)=[];",
        b"<?php [$a, 1=>$b]=[1,2];",
        b"<?php [1=>$a,,2=>$b]=[1,2,3];",
        b"<?php list($a,[$b])=[1,[2]];",
        b"<?php [&$a]=[1];",
        b"<?php [$a,1]=[1,2];",
        b"<?php foreach([[1]] as [&$a]){}",
        b"<?php $a=[1,2];$r=&$a[0];[$x,$y]=$a;",
        b"<?php class C{function f(){[$a]=[1];}}",
        b"<?php list($a);",
    ] { assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}"); }
}

#[test]
fn raw_ir_verifies_unreachable_operands_and_distinct_result() {
    let code = [I::Const{dst:0,value:Value::Int(1)}, I::Return{src:0}, I::DestructureGet{dst:3,array:0,key:1}];
    assert_eq!(execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);
    let code = [I::Const{dst:0,value:Value::Int(1)}, I::Return{src:0}, I::DestructureGet{dst:0,array:0,key:1}];
    assert_eq!(execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);
}

#[test]
fn depth_and_instruction_budgets_remain_bounded() {
    let pattern = format!("<?php {}$a{}=[];", "[".repeat(60), "]".repeat(60));
    assert!(compile(pattern.as_bytes(),DEFAULT_LIMITS).is_err());
    let mut limits=DEFAULT_LIMITS;
    limits.instructions=8;
    assert!(compile(b"<?php [$a,$b,$c]=[1,2,3];",limits).is_err());
}

#[test]
fn missing_keys_in_strict_api_keep_the_existing_error_contract() {
    let p=compile(b"<?php [$a,$b]=[1];",DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::MissingArrayKey);
    }
}
