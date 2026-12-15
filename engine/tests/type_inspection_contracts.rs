#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{self, ArrayMode, Error, Instruction, Limits, TypeOperation},
    DataError, Value,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, expected, "{mode:?}");
    }
}
macro_rules! fixture {
    ($test:ident, $name:literal) => {
        #[test]
        fn $test() {
            check(include_bytes!(concat!("../fixtures/r23/", $name, ".php")),
                  include_bytes!(concat!("../fixtures/r23/", $name, ".expected")));
        }
    };
}
fixture!(scalar_predicates_and_labels, "scalars");
fixture!(numeric_strings_use_complete_decimal_tokens, "numeric");
fixture!(class_names_keep_source_spelling_and_cow, "objects");
fixture!(read_aliases_and_arrays_without_mutation, "aliases");
fixture!(registered_element_read_does_not_create_new_owner, "elements");
fixture!(argument_evaluated_once_and_callable_catalog, "evaluation");
fixture!(scalar_method_domain, "method");
fixture!(returned_table_is_read_and_retired, "returned_array");

#[test]
fn declarations_and_argument_grammar_stay_explicit() {
    for source in [
        b"<?php is_int();".as_slice(),
        b"<?php is_int(1,2);",
        b"<?php is_numeric(other: '1');",
        b"<?php function IS_LONG($value) {}",
        b"<?php function get_debug_type($value) {}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
}

#[test]
fn raw_ir_rejects_invalid_operands_even_when_unreachable() {
    for (dst, src) in [(1, 0), (0, 1)] {
        let code = [
            Instruction::Const { dst: 0, value: Value::Int(1) },
            Instruction::Return { src: 0 },
            Instruction::TypeInspect { dst, src, op: TypeOperation::IsInt },
        ];
        assert_eq!(execution::execute(&code, 1, DEFAULT_LIMITS).unwrap_err(), Error::InvalidSlot);
    }
}

#[test]
fn label_result_respects_string_limit() {
    let program = compile(b"<?php return gettype(1);", DEFAULT_LIMITS).unwrap();
    let limits = Limits { string_bytes: 6, ..DEFAULT_LIMITS };
    for mode in MODES {
        assert_eq!(program.run_with_array_mode(limits, OUTPUT_LIMIT, mode).unwrap_err(),
                   Error::Data(DataError::LimitExceeded));
    }
}

#[test]
fn numeric_string_scans_are_cumulatively_bounded() {
    let program = compile(br#"<?php
        $text = str_repeat('1', 131072);
        for ($i=0; $i<512; ++$i) { $result = is_numeric($text); }
        return true;
    "#, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        assert_eq!(program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(), Error::ResourceLimit);
    }
}
