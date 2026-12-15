#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, compile_source_with_diagnostics, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
    ini::Settings,
};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

macro_rules! positive {
    ($name:ident) => {
        #[test]
        fn $name() {
            let source = include_bytes!(concat!("../fixtures/r34/", stringify!($name), ".php"));
            let program = compile(source, DEFAULT_LIMITS).unwrap();
            for mode in MODES {
                let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
                assert_eq!(output, include_bytes!(concat!("../fixtures/r34/", stringify!($name), ".expected")), "{mode:?}");
            }
        }
    };
}
macro_rules! diagnostic {
    ($name:ident, $exit:literal) => {
        #[test]
        fn $name() {
            let source = include_bytes!(concat!("../fixtures/r34/", stringify!($name), ".php"));
            let program = compile_source_with_diagnostics(source, DEFAULT_LIMITS).unwrap();
            let expected = include_str!(concat!("../fixtures/r34/", stringify!($name), ".expected"))
                .replace("{{FILE}}", "/r34-fixture.php");
            for mode in MODES {
                let (outcome, fatal) = program.run_with_settings(DEFAULT_LIMITS, OUTPUT_LIMIT, mode,
                    b"/r34-fixture.php", true, Some(Settings::displayed()));
                if $exit == 0 { assert!(outcome.result.is_ok(), "{mode:?}"); }
                else { assert!(matches!(outcome.result, Err(Error::UncaughtThrown(_))), "{mode:?}"); }
                let mut actual = outcome.output;
                if let Some(bytes) = fatal { actual.extend(bytes); }
                assert_eq!(actual, expected.as_bytes(), "{mode:?}");
            }
        }
    };
}

positive!(scalar_values);
positive!(constant_expressions);
positive!(declaration_order);
positive!(multiple_declarations);
positive!(array_literal);
positive!(array_nested);
positive!(array_key_rules);
positive!(array_union);
positive!(constant_array_offsets);
positive!(short_circuit);
positive!(namespace_shadow);
positive!(namespace_fallback);
positive!(qualified_namespace);
positive!(namespace_case);
positive!(constant_case);
positive!(constant_imports);
positive!(grouped_imports);
positive!(reopened_namespaces);
positive!(function_constant_disjoint);
positive!(builtin_function_shadow);
positive!(ordered_arguments);
positive!(named_arguments);
positive!(define_from_function);
positive!(conditional_definitions);
positive!(defined_null);
positive!(dynamic_scalar_names);
positive!(dynamic_nonidentifier_names);
positive!(dynamic_lookup_global);
positive!(leading_separator_lookup);
positive!(array_snapshot_input);
positive!(array_snapshot_output);
positive!(recursive_reads);
positive!(finally_definition);
positive!(caught_undefined);
positive!(caught_name_type_errors);
positive!(caught_class_name_error);
positive!(builtin_registry);
positive!(builtin_namespace_shadow);
positive!(string_snapshot);
positive!(magic_values);
diagnostic!(warning_duplicate_const, 0);
diagnostic!(warning_duplicate_define, 0);
diagnostic!(warning_builtin_duplicate, 0);
diagnostic!(warning_case_insensitive, 0);
diagnostic!(warning_null_name, 0);
positive!(binary_names);
diagnostic!(fatal_undefined_bare, 255);
diagnostic!(fatal_undefined_dynamic, 255);
diagnostic!(fatal_undefined_namespace, 255);
