#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{ArrayMode, Instruction}, Value};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(actual, expected, "{mode:?}");
    }
}
macro_rules! fixture {
    ($name:ident) => {
        #[test] fn $name() {
            check(include_bytes!(concat!("../fixtures/r30/", stringify!($name), ".php")),
                  include_bytes!(concat!("../fixtures/r30/", stringify!($name), ".expected")));
        }
    };
}
fixture!(arithmetic);
fixture!(power_and_signs);
fixture!(bit_operations);
fixture!(comparison);
fixture!(lazy_logic);
fixture!(lazy_choices);
fixture!(forward_named);
fixture!(recursion);
fixture!(constructor);
fixture!(property_defaults);
fixture!(method_dispatch);
fixture!(static_methods);
fixture!(parameter_types);
fixture!(lexical_names);
fixture!(binary_strings);
fixture!(nullsafe_and_defaults);
fixture!(constant_result_types);

#[test]
fn runtime_expressions_and_unsupported_default_domains_are_not_smuggled() {
    for source in [
        "<?php function f($a=$b+1){}",
        "<?php function f($a=1+strlen('a')){}",
        "<?php function f($a=false && strlen('a')){}",
        "<?php function f($a=true ? 1 : $b){}",
        "<?php function f($a=UNKNOWN+1){}",
        "<?php function f($a=[1,2]){}",
        "<?php function f($a=new stdClass){}",
        "<?php function f(&$a=1+2){}",
        "<?php class C {public $a=1+strlen('a');}",
        "<?php class C {public function f($a=1+2,$b){}}",
        "<?php class C {public $a=[1,2];}",
    ] { assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
}

#[test]
fn malformed_and_nonassociative_expressions_reject() {
    for source in [
        "<?php function f($a=1+){}",
        "<?php function f($a=(1+2){}",
        "<?php function f($a=1?2:){}",
        "<?php function f($a=1?2:3?4:5){}",
        "<?php function f($a=1<2<3){}",
        "<?php function f($a=1??){}",
        "<?php class C {public $a=1+;}",
    ] { assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
}

#[test]
fn fallible_active_operations_and_bad_parameter_types_reject() {
    for source in [
        "<?php function f($a=1/0){}",
        "<?php function f($a=1%0){}",
        "<?php function f($a=1<<-1){}",
        "<?php function f($a=0**-1){}",
        "<?php function f($a='not numeric'+1){}",
        "<?php function f($a=3.5%2){}",
        "<?php function f(int $a='a'.'b'){}",
        "<?php class C {public $a=1/0;}",
    ] { assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
}

#[test]
fn shared_depth_and_string_limits() {
    let deep = format!("<?php function f($a={}1{}){{}}", "(".repeat(60), ")".repeat(60));
    assert!(compile(deep.as_bytes(), DEFAULT_LIMITS).is_err());
    let mut limits = DEFAULT_LIMITS; limits.string_bytes = 4;
    assert!(compile(b"<?php function f($a='abc'.'def'){}", limits).is_err());
    assert!(compile(b"<?php class C {public $a='abc'.'def';}", limits).is_err());
    let program = compile(b"<?php function f($a='ab'.'cd'){return $a;}return f();", limits).unwrap();
    for mode in MODES {
        let (value, _) = program.run_with_array_mode(limits, OUTPUT_LIMIT, mode).unwrap();
        assert!(matches!(value,Value::Bytes(ref s) if s.as_bytes()==b"abcd"));
    }
}

#[test]
fn cumulative_compile_work_is_not_reset_by_each_call_site() {
    let source = format!("<?php function f($s='{}'.'b'){{return 1;}}{}", "a".repeat(24_000), "f();".repeat(400));
    let error = compile(source.as_bytes(), DEFAULT_LIMITS).unwrap_err();
    assert_eq!(error.message, "constant expression work limit");
}

#[test]
fn folded_defaults_do_not_emit_runtime_binary_instructions() {
    let p = compile(b"<?php function f($a=2+3*4){return $a;}return f();", DEFAULT_LIMITS).unwrap();
    assert!(p.instructions().iter().any(|i| matches!(i,Instruction::Const{value:Value::Int(14),..})));
    assert!(!p.instructions().iter().any(|i| matches!(i,Instruction::Binary{..})));
    for mode in MODES {
        assert!(matches!(p.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap().0,Value::Int(14)));
    }
}
