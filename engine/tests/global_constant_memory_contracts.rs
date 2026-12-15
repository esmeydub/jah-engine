#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error, MAX_IDENTITY_NODES},
    ArrayKey, Value,
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn constant_registry_is_new_for_every_execution_of_the_same_program() {
    let program = compile(br#"<?php
var_dump(defined('PER_REQUEST'));
define('PER_REQUEST', [4, 8]);
echo PER_REQUEST[1], "\n";
"#, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        for _ in 0..3 {
            let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
            assert_eq!(output, b"bool(false)\n8\n", "{mode:?}");
        }
    }
}

#[test]
fn constant_array_owners_survive_function_returns_and_mutable_aliases() {
    let program = compile(br#"<?php
const ORIGINAL = ['inner' => [4, 8]];
function fetch_copy() { return ORIGINAL; }
$copy = fetch_copy();
$alias =& $copy;
$alias['inner'][0] = 17;
echo ORIGINAL['inner'][0], '|', $copy['inner'][0], '|', fetch_copy()['inner'][1];
return [ORIGINAL['inner'][0], $copy['inner'][0]];
"#, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (result, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"4|17|8", "{mode:?}");
        let Value::Array(values) = result else { panic!("{mode:?}: missing owner evidence"); };
        assert!(matches!(values.get(&ArrayKey::int(0)), Some(Value::Int(4))), "{mode:?}");
        assert!(matches!(values.get(&ArrayKey::int(1)), Some(Value::Int(17))), "{mode:?}");
    }
}

#[test]
fn registered_value_outlives_its_defining_frame() {
    let program = compile(br#"<?php
function install_array() {
    $local = ['nested' => [6, 9]];
    define('AFTER_FRAME', $local);
    $local['nested'][0] = 100;
    return 1;
}
install_array();
$copy = AFTER_FRAME;
$copy['nested'][1] = 200;
echo AFTER_FRAME['nested'][0], '|', AFTER_FRAME['nested'][1], '|', $copy['nested'][1];
"#, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"6|9|200", "{mode:?}");
    }
}

#[test]
fn identity_payloads_do_not_escape_into_the_scalar_constant_registry() {
    for source in [
        br"<?php $object=new stdClass; echo 'before'; define('OBJECT_CONSTANT',$object); echo 'after';".as_slice(),
        br"<?php $object=new stdClass; echo 'before'; define('OBJECT_ARRAY',[$object]); echo 'after';",
    ] {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in MODES {
            let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
            assert!(matches!(outcome.result, Err(Error::UnsupportedValue)), "{mode:?}: identity accepted");
            assert_eq!(outcome.output, b"before", "{mode:?}");
        }
    }
}

#[test]
fn dynamic_registry_growth_is_bounded_across_loop_iterations() {
    let program = compile(br"<?php
echo 'before';
for($i=0;$i<1025;$i++) { define('K'.$i, $i); }
echo 'after';
", DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert!(matches!(outcome.result, Err(Error::ResourceLimit)), "{mode:?}");
        assert_eq!(outcome.output, b"before", "{mode:?}");
    }
}

#[test]
fn logically_shared_payloads_still_consume_the_request_metadata_budget() {
    let program = compile(br"<?php
define('FIRST_PAYLOAD', str_repeat('x', 600000));
echo strlen(FIRST_PAYLOAD), '|';
define('SECOND_PAYLOAD', FIRST_PAYLOAD);
echo 'after';
", DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
        assert!(matches!(outcome.result, Err(Error::ResourceLimit)), "{mode:?}");
        assert_eq!(outcome.output, b"600000|", "{mode:?}");
    }
}

#[test]
fn static_constant_names_are_rechecked_against_execution_limits() {
    let program = compile(b"<?php echo 'pre'; const LONG_CONSTANT_NAME = 1; return 1;", DEFAULT_LIMITS).unwrap();
    let mut limits = DEFAULT_LIMITS;
    limits.string_bytes = 4;
    for mode in MODES {
        let outcome = program.run_capturing_output(limits, OUTPUT_LIMIT, mode);
        assert!(matches!(outcome.result, Err(Error::ResourceLimit)), "{mode:?}");
        assert!(outcome.output.is_empty(), "{mode:?}: malformed module executed before validation");
    }
}

#[test]
fn constant_arrays_remain_independent_during_identity_heap_collection() {
    let program = compile(include_bytes!("../fixtures/r34/constant_array_gc.php"), DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (result, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, include_bytes!("../fixtures/r34/constant_array_gc.expected"), "{mode:?}");
        let Value::Array(proof) = result else { panic!("{mode:?}: missing collection evidence"); };
        let Some(Value::Int(iterations)) = proof.get(&ArrayKey::int(0)) else {
            panic!("{mode:?}: missing allocation count");
        };
        assert!(usize::try_from(*iterations).unwrap() > MAX_IDENTITY_NODES, "{mode:?}: insufficient collection pressure");
        assert!(matches!(proof.get(&ArrayKey::int(1)), Some(Value::Int(8))), "{mode:?}: immutable owner changed");
        assert!(matches!(proof.get(&ArrayKey::int(2)), Some(Value::Int(21))), "{mode:?}: private copy lost");
    }
}
