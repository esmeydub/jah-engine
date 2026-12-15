#![forbid(unsafe_code)]
//! R46: bounded fixed-parameter default binding in the existing call ABI.
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error, MAX_ARGS},
};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

fn expect(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("R46 source must compile");
    for mode in MODES {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("R46 source must execute");
        assert_eq!(actual.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn global_positional() {
    expect(include_bytes!("../fixtures/r46/global_positional.php"),
        include_bytes!("../fixtures/r46/global_positional.expected"));
}

#[test]
fn global_named() {
    expect(include_bytes!("../fixtures/r46/global_named.php"),
        include_bytes!("../fixtures/r46/global_named.expected"));
}

#[test]
fn empty_and_null() {
    expect(include_bytes!("../fixtures/r46/empty_and_null.php"),
        include_bytes!("../fixtures/r46/empty_and_null.expected"));
}

#[test]
fn static_override() {
    expect(include_bytes!("../fixtures/r46/static_override.php"),
        include_bytes!("../fixtures/r46/static_override.expected"));
}

#[test]
fn instance_override() {
    expect(include_bytes!("../fixtures/r46/instance_override.php"),
        include_bytes!("../fixtures/r46/instance_override.expected"));
}

#[test]
fn invoke_defaults() {
    expect(include_bytes!("../fixtures/r46/invoke_defaults.php"),
        include_bytes!("../fixtures/r46/invoke_defaults.expected"));
}

#[test]
fn closure_capture_defaults() {
    expect(include_bytes!("../fixtures/r46/closure_capture_defaults.php"),
        include_bytes!("../fixtures/r46/closure_capture_defaults.expected"));
}

#[test]
fn arrow_nested_defaults() {
    expect(include_bytes!("../fixtures/r46/arrow_nested_defaults.php"),
        include_bytes!("../fixtures/r46/arrow_nested_defaults.expected"));
}

#[test]
fn receiver_defaults() {
    expect(include_bytes!("../fixtures/r46/receiver_defaults.php"),
        include_bytes!("../fixtures/r46/receiver_defaults.expected"));
}

#[test]
fn capture_reference_defaults() {
    expect(include_bytes!("../fixtures/r46/capture_reference_defaults.php"),
        include_bytes!("../fixtures/r46/capture_reference_defaults.expected"));
}

#[test]
fn evaluation_order() {
    expect(include_bytes!("../fixtures/r46/evaluation_order.php"),
        include_bytes!("../fixtures/r46/evaluation_order.expected"));
}

#[test]
fn default_storage_isolation() {
    expect(include_bytes!("../fixtures/r46/default_storage_isolation.php"),
        include_bytes!("../fixtures/r46/default_storage_isolation.expected"));
}

#[test]
fn typed_global_defaults() {
    expect(include_bytes!("../fixtures/r46/typed_global_defaults.php"),
        include_bytes!("../fixtures/r46/typed_global_defaults.expected"));
}

#[test]
fn invalid_binding_does_not_enter_callee_or_erase_prior_output() {
    let inputs: &[(&[u8], Error)] = &[
        (b"<?php function f($a,$b=2){echo 'body';} echo 'before'; call_user_func('f');", Error::ArgumentCount),
        (b"<?php function f($a,$b=2){echo 'body';} echo 'before'; call_user_func_array('f',['b'=>3]);", Error::ArgumentCount),
        (b"<?php function f($a=1,$b=2){echo 'body';} echo 'before'; call_user_func_array('f',['B'=>3]);", Error::UnsupportedOperands),
        (b"<?php function f($a=1,$b=2){echo 'body';} echo 'before'; call_user_func_array('f',['b'=>3,12=>4]);", Error::UnsupportedOperands),
        (b"<?php function f($a=1,$b=2){echo 'body';} echo 'before'; call_user_func_array('f',[12=>3,'a'=>4]);", Error::UnsupportedOperands),
        (b"<?php function f(&$a,$b=2){echo 'body';} echo 'before'; call_user_func('f',3);", Error::ReferenceArgument),
        (b"<?php class C { public function f($a=1){echo 'body';} } $o=new C(); echo 'before'; call_user_func_array([$o,'f'],['this'=>3]);", Error::UnsupportedOperands),
    ];
    for &(source, error) in inputs {
        let program = compile(source, DEFAULT_LIMITS).expect("R46 invalid binding source must compile");
        for mode in MODES {
            let actual = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
            assert_eq!(actual.result.unwrap_err(), error, "{source:?}, {mode:?}");
            assert_eq!(actual.output.as_slice(), b"before");
        }
    }
}

#[test]
fn unsupported_default_forms_keep_their_explicit_boundary() {
    for source in [
        b"<?php $f=function($a=1,$b){return $b;};".as_slice(),
        b"<?php $f=fn($a=[])=>$a;".as_slice(),
        b"<?php $f=function(&$a=1){return $a;};".as_slice(),
        b"<?php $f=fn($a=$b)=>$a;".as_slice(),
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}");
    }
}

#[test]
fn maximum_fixed_formals_and_named_tail_stay_bounded() {
    let parameters = (0..MAX_ARGS).map(|i|format!("$p{i}={i}")).collect::<Vec<_>>().join(",");
    let last = MAX_ARGS - 1;
    let source = format!("<?php $f=fn({parameters})=>$p{last}; echo $f(), '|', call_user_func_array($f,['p{last}'=>42]);");
    expect(source.as_bytes(), format!("{last}|42").as_bytes());
    let too_many = format!("<?php $f=fn({parameters},$overflow=0)=>0;");
    assert!(compile(too_many.as_bytes(), DEFAULT_LIMITS).is_err());
}

#[test]
fn metadata_cannot_bypass_execution_string_limit() {
    let program = compile(b"<?php $f=fn($x='abcde')=>$x; echo $f();", DEFAULT_LIMITS).unwrap();
    let mut limits = DEFAULT_LIMITS;
    limits.string_bytes = 4;
    for mode in MODES {
        let actual = program.run_capturing_output(limits, OUTPUT_LIMIT, mode);
        assert_eq!(actual.result.unwrap_err(), Error::ResourceLimit);
        assert!(actual.output.is_empty());
    }
}

#[test]
fn optional_arguments_and_receiver_survive_creator_and_heap_pressure() {
    expect(b"<?php class Box46 { public $v=40; public function make(){return fn($x=2)=>$this->v+$x;} } $o=new Box46(); $f=$o->make(); unset($o); $i=0; while($i<9000){$tmp=new Box46(); ++$i;} unset($tmp); echo $f();", b"42");
}
