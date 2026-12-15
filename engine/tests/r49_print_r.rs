#![forbid(unsafe_code)]
//! R49: bounded native print_r rendering, return ownership and error contracts.
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{ArrayMode, Error, Instruction, execute_with_array_mode}, DataError, Value};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn expect(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("R49 source must compile");
    for mode in MODES {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).expect("R49 source must execute");
        assert_eq!(actual.as_slice(), expected, "{mode:?}");
    }
}
macro_rules! fixture {
    ($name:ident) => {
        #[test] fn $name() {
            expect(include_bytes!(concat!("../fixtures/r49/", stringify!($name), ".php")),
                   include_bytes!(concat!("../fixtures/r49/", stringify!($name), ".expected")));
        }
    };
}
fixture!(scalars);
fixture!(return_scalars);
fixture!(nested_tables);
fixture!(keys_and_binary);
fixture!(array_cow);
fixture!(key_unset);
fixture!(objects);
fixture!(cycles);
fixture!(visibility);
fixture!(flag_coercion);
fixture!(named_order);
fixture!(argument_snapshot);
fixture!(callable_inventory);
fixture!(flag_errors);
fixture!(method_scalar);
fixture!(array_reference);

#[test]
fn return_limit_exact_and_one_below() {
    let program = compile(b"<?php return print_r([1,2,3],true);", DEFAULT_LIMITS).unwrap();
    let expected = b"Array\n(\n    [0] => 1\n    [1] => 2\n    [2] => 3\n)\n";
    for mode in MODES {
        let mut limits = DEFAULT_LIMITS;
        limits.string_bytes = expected.len();
        let (value, out) = program.run_with_array_mode(limits, 0, mode).unwrap();
        assert!(out.is_empty());
        let Value::Bytes(value) = value else { panic!("expected bytes"); };
        assert_eq!(value.as_bytes(), expected);
        limits.string_bytes -= 1;
        let outcome = program.run_capturing_output(limits, 0, mode);
        assert!(matches!(outcome.result, Err(Error::Data(DataError::LimitExceeded))));
        assert!(outcome.output.is_empty());
    }
}

#[test]
fn output_limit_preserves_previous_bytes() {
    let program = compile(b"<?php echo 'prefix';print_r([1]);", DEFAULT_LIMITS).unwrap();
    let expected = b"prefixArray\n(\n    [0] => 1\n)\n";
    for mode in MODES {
        let (_, out) = program.run_with_array_mode(DEFAULT_LIMITS, expected.len(), mode).unwrap();
        assert_eq!(out.as_slice(), expected);
        let outcome = program.run_capturing_output(DEFAULT_LIMITS, expected.len()-1, mode);
        assert!(matches!(outcome.result, Err(Error::Data(DataError::LimitExceeded))));
        assert_eq!(outcome.output.as_slice(), b"prefix");
    }
}

#[test]
fn unsupported_debug_node_does_not_fabricate_or_partially_print() {
    let program = compile(b"<?php echo 'prefix';$f=function(){return 1;};print_r([1,$f]);", DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert!(matches!(outcome.result, Err(Error::UnsupportedValue)));
        assert_eq!(outcome.output.as_slice(), b"prefix");
    }
}

#[test]
fn invalid_ir_slots_are_rejected() {
    let code = [Instruction::PrintR { dst:0, src:1, return_flag:Some(9) }, Instruction::Return { src:0 }];
    for mode in MODES {
        assert!(matches!(execute_with_array_mode(&code,2,DEFAULT_LIMITS,OUTPUT_LIMIT,mode),Err(Error::InvalidSlot)));
    }
}

#[test]
fn malformed_calls_remain_rejected() {
    for code in [
        b"<?php print_r();".as_slice(), b"<?php print_r(1,true,3);",
        b"<?php print_r(value:1,value:2);", b"<?php print_r(return:true,1);",
        b"<?php function print_r($x){return $x;}",
    ] { assert!(compile(code,DEFAULT_LIMITS).is_err()); }
}
