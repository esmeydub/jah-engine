#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, compile_source_with_diagnostics, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
macro_rules! positive {
    ($name:ident) => {
        #[test] fn $name() {
            let program = compile(include_bytes!(concat!("../fixtures/r32/", stringify!($name), ".php")), DEFAULT_LIMITS).unwrap();
            for mode in MODES {
                let (_, bytes) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
                assert_eq!(bytes, include_bytes!(concat!("../fixtures/r32/", stringify!($name), ".expected")), "{mode:?}");
            }
        }
    };
}
macro_rules! negative {
    ($name:ident) => {
        #[test] fn $name() {
            let source = include_bytes!(concat!("../fixtures/r32/", stringify!($name), ".php"));
            assert!(compile(source, DEFAULT_LIMITS).is_err());
            let error = compile_source_with_diagnostics(source, DEFAULT_LIMITS).unwrap_err();
            let diagnostic = error.declaration.expect("must be a PHP declaration diagnostic");
            assert!(!diagnostic.parse);
            assert_eq!(diagnostic.message.as_bytes(), include_bytes!(concat!("../fixtures/r32/", stringify!($name), ".diagnostic")));
        }
    };
}
positive!(nullable_parameter);
positive!(untyped_parameter);
positive!(optional_parameter);
positive!(fewer_required);
positive!(nullable_return);
positive!(union_return);
positive!(literal_return);
positive!(mixed_return);
positive!(added_return);
positive!(class_return_declaration);
positive!(intersection_return_declaration);
positive!(dnf_return_declaration);
positive!(simultaneous_interfaces);
positive!(interface_diamond);
positive!(protected_property_prototype);
positive!(protected_method_prototype);
positive!(static_access_before_arguments);
positive!(protected_origins);
positive!(private_lexical_dispatch);
positive!(private_ancestor_virtual_call);
positive!(private_signature_independence);
positive!(private_ancestor_does_not_grant_access);
positive!(namespace_contracts);
positive!(static_array_return);
positive!(static_object_return);
positive!(self_parent_return);
positive!(never_covariance);
negative!(reject_parameter_narrowing);
negative!(reject_return_widening);
negative!(reject_optional_removal);
negative!(reject_extra_required);
negative!(reject_parent_return_change);
negative!(reject_return_removal);
negative!(reject_scalar_coercion_as_subtype);
negative!(reject_union_return_widening);
negative!(reject_interface_explicit_abstract);
negative!(reject_final_override);
negative!(reject_visibility_reduction);
negative!(reject_property_type_change);
negative!(reject_property_type_removal);
negative!(reject_property_type_addition);
negative!(reject_property_default);
negative!(reject_property_null_default);

#[test]
fn static_object_return_gc() {
    use php_rust_engine::{execution::MAX_IDENTITY_NODES, ArrayKey, Value};
    let program = compile(
        include_bytes!("../fixtures/r32/static_object_return_gc.php"), DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        let (result, bytes) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(bytes, include_bytes!("../fixtures/r32/static_object_return_gc.expected"), "{mode:?}");
        let Value::Array(proof) = result else { panic!("{mode:?}: missing allocation and retention results"); };
        assert_eq!(proof.len(), 4, "{mode:?}");
        // Each completed iteration allocates an object with a self edge. The
        // identity heap has a fixed capacity and only collection retires objects;
        // successful allocation beyond that capacity proves collection occurred
        // in each phase, not merely that the pressure helper was called.
        for (index, phase) in [(0, "inside the typed static call"), (1, "after the creating frame returned")] {
            let Some(Value::Int(completed)) = proof.get(&ArrayKey::int(index)) else {
                panic!("{mode:?}: missing completed allocation count {phase}");
            };
            let completed = usize::try_from(*completed).expect("completed allocation count must be nonnegative");
            assert!(completed > MAX_IDENTITY_NODES, "{mode:?}: insufficient allocation pressure {phase}: {completed}");
        }
        assert!(matches!(proof.get(&ArrayKey::int(2)), Some(Value::Bool(true))), "{mode:?}: return changed object identity");
        assert!(matches!(proof.get(&ArrayKey::int(3)), Some(Value::Int(8))), "{mode:?}: returned object lost its field value");
    }
}

#[test]
fn raw_ir_cannot_fabricate_source_static_authority_even_in_dead_code() {
    use php_rust_engine::{execution::{self, Function, Instruction as I, Error}, Value};
    let functions = [Function {
        code: vec![I::Const { dst: 0, value: Value::Null }, I::Return { src: 0 }],
        slots: 1, params: 0, ref_mask: 0,
    }];
    let code = [I::Const { dst: 0, value: Value::Null }, I::Return { src: 0 },
                I::StaticMethodAccess { function: 0 }];
    for mode in MODES {
        let result = execution::execute_class_module(&code, 1, &functions, &[], DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert!(matches!(result, Err(Error::InvalidProgram)));
    }
}

#[test]
fn typed_method_results_keep_identity_and_contents() {
    for source in [
        b"<?php class A{function f():A{return $this;}}$a=new A;echo (int)($a->f()===$a);".as_slice(),
        b"<?php class A{function f():array{return [1];}}$a=new A;$v=$a->f();echo $v[0];",
        b"<?php class A{function f():A{return new A;}}$a=new A;echo (int)($a->f()!==$a);",
    ] {
        let program=compile(source, DEFAULT_LIMITS).unwrap();
        for mode in MODES {
            let (_,out)=program.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
            assert_eq!(out,b"1","{mode:?}");
        }
    }
}

#[test]
fn static_private_homonym_keeps_static_calls_and_rejects_object_dispatch() {
    let static_source = br#"<?php class A{private function f(){}}
class B extends A{public static function f(){echo "B\n";}} B::f();"#;
    let program = compile(static_source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"B\n", "{mode:?}");
    }
    let object_source = br#"<?php class A{private function f(){}}
class B extends A{public static function f(){echo "B\n";}} $b=new B; $b->f();"#;
    let error = compile_source_with_diagnostics(object_source, DEFAULT_LIMITS).unwrap_err();
    assert!(error.declaration.is_none());
    assert_eq!(error.message, "static method via object with inherited private homonym unsupported");
}

#[test]
fn abstract_hiding_private_requires_declaration_aware_callable_metadata() {
    for source in [
        b"<?php class A{private static function f(){}} abstract class B extends A{abstract public static function f();}".as_slice(),
        b"<?php class A{private function f(){}} abstract class B extends A{abstract public function f();}",
    ] {
        let error = compile_source_with_diagnostics(source, DEFAULT_LIMITS).unwrap_err();
        assert!(error.declaration.is_none());
        assert_eq!(error.message, "abstract method hiding private ancestor requires declaration-aware callable metadata");
    }
}
