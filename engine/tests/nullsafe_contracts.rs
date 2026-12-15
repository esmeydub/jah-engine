#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, compile_with_php_diagnostics, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{execute, ArrayMode, Error, Instruction as I}, ini::Settings, DataError, Value,
};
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
            check(include_bytes!(concat!("../fixtures/r28/", $file, ".php")),
                  include_bytes!(concat!("../fixtures/r28/", $file, ".expected")));
        }
    };
}
fixture!(property_reads, "properties");
fixture!(whole_chain_and_multiple_guards, "chains");
fixture!(dimension_keys_skipped, "indexes");
fixture!(method_defaults_named_arguments_and_skip, "methods");
fixture!(nested_argument_chains_are_independent, "nested_arguments");
fixture!(transparent_parentheses_and_value_consumption, "grouping");
fixture!(quiet_property_reads_and_undefined_receiver, "quiet");
fixture!(alias_and_property_cell_identity, "aliases");
fixture!(function_result_receiver_evaluated_once, "functions");
fixture!(qualified_class_and_member_names, "namespace");
fixture!(operator_precedence, "operators");
fixture!(loop_reentry_has_no_stale_result, "loop");
fixture!(finally_paths, "finally");
fixture!(instance_receiver_invariant, "instance_this");
fixture!(quiet_known_method_chain, "quiet_method");
fixture!(quiet_dimension_keys, "quiet_index");

#[test]
fn php_diagnostics_distinguish_skipped_and_actual_null_and_missing_fields() {
    let source = include_bytes!("../fixtures/r28/diagnostics.php");
    let expected = include_str!("../fixtures/r28/diagnostics.expected").replace("@FIXTURE@", "contract.php");
    let p = compile_with_php_diagnostics(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = p.run_with_settings(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"contract.php", true, Some(Settings::displayed()));
        assert!(outcome.result.is_ok(), "{:?}", outcome.result);
        assert!(fatal.is_none());
        assert_eq!(outcome.output, expected.as_bytes());
        let mut silent = Settings::displayed();
        silent.apply("display_errors=0").unwrap();
        let (quiet, fatal) = p.run_with_settings(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"contract.php", true, Some(silent));
        assert!(quiet.result.is_ok());
        assert!(fatal.is_none());
        assert_eq!(quiet.output, b"NULL\nNULL\nNULL\nNULL\nNULL\nbool(false)\nbool(true)\nint(7)\nNULL\n");
    }
}

#[test]
fn ordinary_reads_keep_strict_api_and_guard_is_not_truthiness() {
    for (source, error) in [
        (b"<?php return $u?->p;".as_slice(), Error::UndefinedSlot),
        (b"<?php $f=false;return $f?->p;", Error::UnsupportedOperands),
        (b"<?php $o=new stdClass();return $o?->missing;", Error::MissingProperty),
        (b"<?php $o=new stdClass();$o->p=null;return $o?->p->x;", Error::UnsupportedOperands),
    ] {
        let p = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in MODES {
            assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(), error);
        }
    }
    check(b"<?php $n=null;var_dump($n?->p->x);",b"NULL\n");
}

#[test]
fn write_reference_and_invalid_isset_contexts_remain_rejected() {
    for source in [
        b"<?php $o?->x=1;".as_slice(),
        b"<?php $o?->x+=1;",
        b"<?php $o?->x??=1;",
        b"<?php ++$o?->x;",
        b"<?php ++$o->x?->y;",
        b"<?php $o?->x++;",
        b"<?php unset($o?->x);",
        b"<?php $r=&$o?->x;",
        b"<?php $o?->$name;",
        b"<?php $o?->;",
        b"<?php class C{public function f(){return 1;}} isset($o?->f());",
    ] { assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}"); }
}

#[test]
fn raw_ir_validates_even_unreachable_and_scalar_routes_agree() {
    for (value, expected) in [(Value::Null,false),(Value::Bool(false),true),(Value::Int(0),true)] {
        let p = [I::Const { dst:0,value:value.share() }, I::NullsafeCheck { dst:1,src:0 }, I::Return {src:1}];
        assert!(matches!(execute(&p,2,DEFAULT_LIMITS).unwrap(),Value::Bool(v) if v==expected));
        let p = [I::Const {dst:0,value}, I::ObjectNew {dst:2}, I::NullsafeCheck {dst:1,src:0}, I::Return {src:1}];
        assert!(matches!(execute(&p,3,DEFAULT_LIMITS).unwrap(),Value::Bool(v) if v==expected));
    }
    let p = [I::Const {dst:0,value:Value::Null}, I::Return {src:0}, I::NullsafeCheck {dst:1,src:99}];
    assert_eq!(execute(&p,2,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);
    let p = [I::Const {dst:0,value:Value::Null}, I::Return {src:0}, I::NullsafeCheck {dst:0,src:0}];
    assert_eq!(execute(&p,2,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);
}

#[test]
fn instruction_slot_and_output_budgets() {
    let source = b"<?php $n=null;var_dump($n?->x?->y?->z);";
    let mut limits = DEFAULT_LIMITS;
    limits.instructions=8;
    assert!(compile(source, limits).is_err());
    limits=DEFAULT_LIMITS;
    limits.slots=3;
    assert!(compile(source, limits).is_err());
    let p = compile_with_php_diagnostics(b"<?php $f=false;echo 'A';var_dump($f?->x);",DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, _) = p.run_with_settings(DEFAULT_LIMITS,1,mode,b"contract.php",true,Some(Settings::displayed()));
        assert_eq!(outcome.result.unwrap_err(),Error::Data(DataError::LimitExceeded));
        assert_eq!(outcome.output,b"A");
    }
}
