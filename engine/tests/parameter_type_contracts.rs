#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, compile_source_with_diagnostics, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

macro_rules! positive {
    ($name:ident) => {
        #[test]
        fn $name() {
            let source = include_bytes!(concat!("../fixtures/r33/", stringify!($name), ".php"));
            let program = compile(source, DEFAULT_LIMITS).unwrap();
            for mode in MODES {
                let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
                assert_eq!(output, include_bytes!(concat!("../fixtures/r33/", stringify!($name), ".expected")), "{mode:?}");
            }
        }
    };
}

macro_rules! negative {
    ($name:ident) => {
        #[test]
        fn $name() {
            let source = include_bytes!(concat!("../fixtures/r33/", stringify!($name), ".php"));
            assert!(compile(source, DEFAULT_LIMITS).is_err());
            let error = compile_source_with_diagnostics(source, DEFAULT_LIMITS).unwrap_err();
            let diagnostic = error.declaration.expect("must be a PHP declaration diagnostic");
            assert!(!diagnostic.parse);
            assert_eq!(diagnostic.message.as_bytes(), include_bytes!(concat!("../fixtures/r33/", stringify!($name), ".diagnostic")));
        }
    };
}

positive!(mixed_values);
positive!(mixed_default_scalar);
positive!(array_copy_on_write);
positive!(object_identity);
positive!(class_parameter);
positive!(intersection_parameter);
positive!(class_interface_union);
positive!(dnf_parameter);
positive!(nullable_array);
positive!(nullable_object);
positive!(literal_booleans);
positive!(union_exact_preference);
positive!(union_weak_coercion);
positive!(union_int_string);
positive!(variadic_array);
positive!(variadic_dnf);
positive!(static_parameters);
positive!(static_dnf_return);
positive!(namespace_alias_parameter);
positive!(fully_qualified_parameter);
positive!(class_contravariance);
positive!(mixed_contravariance);
positive!(union_contravariance);
positive!(dnf_contravariance);
positive!(iterable_array);
positive!(callable_existing_forms);
positive!(caught_type_errors);
positive!(unresolved_class_rejection);
positive!(default_scalar_promotion);
positive!(scalar_instance_general);
negative!(reject_void_parameter);
negative!(reject_never_parameter);
negative!(reject_static_parameter);
negative!(reject_nullable_mixed);
negative!(reject_mixed_union);
negative!(reject_duplicate_union);
negative!(reject_true_false_union);
negative!(reject_object_class_union);
negative!(reject_scalar_intersection);
negative!(reject_default_object);
negative!(reject_default_union);
negative!(reject_mixed_narrowing);
negative!(reject_union_narrowing);
negative!(reject_class_narrowing);
negative!(reject_qualified_builtin);
negative!(reject_self_intersection);
