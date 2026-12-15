#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error, MAX_IDENTITY_NODES},
    ArrayKey, Value,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn typed_intersection_argument_remains_rooted_across_collection_and_return() {
    let program = compile(
        include_bytes!("../fixtures/r33/parameter_object_gc.php"), DEFAULT_LIMITS,
    ).unwrap();
    for mode in MODES {
        let (result, bytes) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(bytes, include_bytes!("../fixtures/r33/parameter_object_gc.expected"), "{mode:?}");
        let Value::Array(proof) = result else { panic!("{mode:?}: missing collection proof"); };
        assert_eq!(proof.len(), 4, "{mode:?}");
        // Every completed iteration creates a self-cyclic object. Two distinct
        // phases exceed the identity heap capacity; the creator frame is gone
        // before the second phase. The argument and return must keep one identity.
        for (index, phase) in [(0, "typed parameter frame"), (1, "after creator return")] {
            let Some(Value::Int(completed)) = proof.get(&ArrayKey::int(index)) else {
                panic!("{mode:?}: missing allocation count during {phase}");
            };
            assert!(usize::try_from(*completed).unwrap() > MAX_IDENTITY_NODES,
                "{mode:?}: insufficient allocation pressure during {phase}");
        }
        assert!(matches!(proof.get(&ArrayKey::int(2)), Some(Value::Bool(true))), "{mode:?}: identity changed");
        assert!(matches!(proof.get(&ArrayKey::int(3)), Some(Value::Int(8))), "{mode:?}: field lost");
    }
}

#[test]
fn general_annotation_does_not_widen_instance_argument_domain() {
    for source in [
        b"<?php class A { function take(mixed $x) { return 1; } } $a=new A; return $a->take([]);".as_slice(),
        b"<?php class A { function take(array|int $x) { return 1; } } $a=new A; return $a->take([]);",
        b"<?php class A { function take(object $x) { return 1; } } $a=new A; return $a->take($a);",
    ] {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in MODES {
            assert!(matches!(program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode),
                Err(Error::UnsupportedValue)), "{mode:?}: general annotation widened an instance frame");
        }
    }
}

#[test]
fn general_reference_contracts_remain_outside_the_supported_domain() {
    for source in [
        b"<?php function f(array &$value) {}".as_slice(),
        b"<?php function f(int|string &$value) {}",
        b"<?php function f(mixed &$value) {}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
}

#[test]
fn parameter_type_failure_preserves_caller_ownership_and_reentry() {
    let program = compile(br#"<?php
class Item { public $n = 8; }
function retain(Item|int $item) { return $item; }
$item = new Item;
$array = [$item];
try { retain($array); } catch (TypeError $error) { echo "caught\n"; }
$same = retain($item);
$alias = $array[0];
$alias->n = 9;
echo $same->n, "\n";
return [$same === $item, $item->n];
"#, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (result, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"caught\n9\n", "{mode:?}");
        let Value::Array(values) = result else { panic!("{mode:?}: missing retained identity"); };
        assert!(matches!(values.get(&ArrayKey::int(0)), Some(Value::Bool(true))), "{mode:?}");
        assert!(matches!(values.get(&ArrayKey::int(1)), Some(Value::Int(9))), "{mode:?}");
    }
}
