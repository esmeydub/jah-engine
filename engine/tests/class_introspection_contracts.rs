#![forbid(unsafe_code)]

use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn lineage_and_builtin_sets_are_checked_without_converting_nonobjects() {
    let program = compile(
        br#"<?php
        class RootType {}
        class MidType extends RootType {}
        class LeafType extends MidType {}
        $leaf = new LeafType;
        $typeError = new TypeError;
        $division = new DivisionByZeroError;
        var_dump($leaf instanceof RootType, $leaf instanceof MidType,
                 $leaf instanceof \LeafType, $leaf instanceof MissingType,
                 new stdclass instanceof StdClass, "LeafType" instanceof LeafType,
                 !$leaf instanceof RootType, $leaf instanceof RootType && true,
                 $typeError instanceof Throwable, $typeError instanceof Error,
                 $typeError instanceof Exception, $division instanceof ArithmeticError);
    "#,
        DEFAULT_LIMITS,
    )
    .unwrap();
    let expected = [
        true, true, true, false, true, false, false, true, true, true, false, true,
    ];
    for mode in MODES {
        let stdout: Vec<_> = expected
            .iter()
            .flat_map(|value| {
                if *value {
                    b"bool(true)\n".as_slice()
                } else {
                    b"bool(false)\n"
                }
                .iter()
                .copied()
            })
            .collect();
        assert_eq!(
            program
                .run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
                .unwrap()
                .1,
            stdout
        );
    }
}

#[test]
fn class_name_shares_storage_and_preserves_ownership_and_identity() {
    let program = compile(br#"<?php
        class SourceSpelling {}
        class LeafSpelling extends SourceSpelling {}
        $leaf = new LeafSpelling();
        $alias =& $leaf;
        $name = get_class(object: $alias);
        $name[0] = "x";
        echo $name, "|", get_class($leaf), "|", get_class(new stdClass), "|", get_class(new ValueError);
    "#, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        assert_eq!(
            program
                .run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
                .unwrap()
                .1,
            b"xeafSpelling|LeafSpelling|stdClass|ValueError"
        );
    }
}

#[test]
fn invalid_get_class_arguments_are_catchable_and_preserve_destination() {
    let program = compile(
        br#"<?php
        $value = 42;
        $saved = "kept";
        try { $saved = get_class($value); }
        catch (TypeError $error) { echo $error->getMessage(), "|"; }
        echo $saved;
    "#,
        DEFAULT_LIMITS,
    )
    .unwrap();
    for mode in MODES {
        assert_eq!(
            program
                .run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
                .unwrap()
                .1,
            b"get_class(): Argument #1 ($object) must be of type object, int given|kept"
        );
    }
}

#[test]
fn class_name_materialization_respects_runtime_string_limit() {
    let program = compile(b"<?php return get_class(new stdClass);", DEFAULT_LIMITS).unwrap();
    let limits = php_rust_engine::execution::Limits {
        string_bytes: 7,
        ..DEFAULT_LIMITS
    };
    for mode in MODES {
        let err = program
            .run_with_array_mode(limits, OUTPUT_LIMIT, mode)
            .unwrap_err();
        assert_eq!(err, Error::Data(php_rust_engine::DataError::LimitExceeded));
    }
}

#[test]
fn dynamic_rhs_and_invalid_class_scopes() {
    let p = compile(
        b"<?php $o = new stdClass(); $name='stdClass'; return $o instanceof $name;",
        DEFAULT_LIMITS,
    )
    .unwrap();
    for mode in MODES {
        assert!(matches!(
            p.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
                .unwrap()
                .0,
            php_rust_engine::Value::Bool(true)
        ));
    }
    for source in [
        b"<?php $o = new stdClass(); return $o instanceof self;".as_slice(),
        b"<?php return get_class();",
        b"<?php function get_class($object) {}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
}
