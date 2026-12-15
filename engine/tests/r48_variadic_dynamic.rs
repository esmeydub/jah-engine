#![forbid(unsafe_code)]
//! R48: by-value variadic closures and dynamic argument binding.
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{ArrayMode, Error, MAX_ARGS}};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn expect(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("R48 source must compile");
    for mode in MODES {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).expect("R48 source must execute");
        assert_eq!(output.as_slice(), expected, "{mode:?}");
    }
}

#[test]
fn empty_and_positional() {
    expect(include_bytes!("../fixtures/r48/empty_and_positional.php"), include_bytes!("../fixtures/r48/empty_and_positional.expected"));
}

#[test]
fn arrow_rest() {
    expect(include_bytes!("../fixtures/r48/arrow_rest.php"), include_bytes!("../fixtures/r48/arrow_rest.expected"));
}

#[test]
fn optional_prefix() {
    expect(include_bytes!("../fixtures/r48/optional_prefix.php"), include_bytes!("../fixtures/r48/optional_prefix.expected"));
}

#[test]
fn named_rest() {
    expect(include_bytes!("../fixtures/r48/named_rest.php"), include_bytes!("../fixtures/r48/named_rest.expected"));
}

#[test]
fn named_fixed_and_rest() {
    expect(include_bytes!("../fixtures/r48/named_fixed_and_rest.php"), include_bytes!("../fixtures/r48/named_fixed_and_rest.expected"));
}

#[test]
fn global_variadic_dispatch() {
    expect(include_bytes!("../fixtures/r48/global_variadic_dispatch.php"), include_bytes!("../fixtures/r48/global_variadic_dispatch.expected"));
}

#[test]
fn stdclass_variadic_dump() {
    expect(include_bytes!("../fixtures/r48/stdclass_variadic_dump.php"), include_bytes!("../fixtures/r48/stdclass_variadic_dump.expected"));
}

#[test]
fn general_array_variadic() {
    expect(include_bytes!("../fixtures/r48/general_array_variadic.php"), include_bytes!("../fixtures/r48/general_array_variadic.expected"));
}

#[test]
fn scalar_coercion() {
    expect(include_bytes!("../fixtures/r48/scalar_coercion.php"), include_bytes!("../fixtures/r48/scalar_coercion.expected"));
}

#[test]
fn array_cow() {
    expect(include_bytes!("../fixtures/r48/array_cow.php"), include_bytes!("../fixtures/r48/array_cow.expected"));
}

#[test]
fn object_identity() {
    expect(include_bytes!("../fixtures/r48/object_identity.php"), include_bytes!("../fixtures/r48/object_identity.expected"));
}

#[test]
fn reference_capture() {
    expect(include_bytes!("../fixtures/r48/reference_capture.php"), include_bytes!("../fixtures/r48/reference_capture.expected"));
}

#[test]
fn evaluation_order() {
    expect(include_bytes!("../fixtures/r48/evaluation_order.php"), include_bytes!("../fixtures/r48/evaluation_order.expected"));
}

#[test]
fn receiver() {
    expect(include_bytes!("../fixtures/r48/receiver.php"), include_bytes!("../fixtures/r48/receiver.expected"));
}

#[test]
fn fresh_rest() {
    expect(include_bytes!("../fixtures/r48/fresh_rest.php"), include_bytes!("../fixtures/r48/fresh_rest.expected"));
}

#[test]
fn typed_failure_before_body() {
    expect(include_bytes!("../fixtures/r48/typed_failure_before_body.php"), include_bytes!("../fixtures/r48/typed_failure_before_body.expected"));
}

#[test]
fn invalid_variadic_binding_does_not_enter_body() {
    let inputs: &[(&[u8], Error)] = &[
        (b"<?php $f=function($a,...$r){echo 'body';};echo 'before';$f();", Error::ArgumentCount),
        (b"<?php $f=function($a,...$r){echo 'body';};echo 'before';call_user_func_array($f,['z'=>2]);", Error::ArgumentCount),
        (b"<?php $f=function($a,...$r){echo 'body';};echo 'before';call_user_func_array($f,[1,'a'=>2]);", Error::UnsupportedOperands),
        (b"<?php $f=function(...$r){echo 'body';};echo 'before';call_user_func_array($f,['z'=>2,7=>1]);", Error::UnsupportedOperands),
        (b"<?php function f(&$a,...$r){echo 'body';}echo 'before';call_user_func_array('f',[1,2]);", Error::ReferenceArgument),
    ];
    for &(source, error) in inputs {
        let program = compile(source, DEFAULT_LIMITS).expect("R48 invalid call must parse");
        for mode in MODES {
            let actual = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
            assert_eq!(actual.result.unwrap_err(), error, "{source:?}, {mode:?}");
            assert_eq!(actual.output.as_slice(), b"before");
        }
    }
}

#[test]
fn variadic_declaration_limits_and_unsupported_reference_forms() {
    for source in [
        b"<?php $f=function(...$r,$late){};".as_slice(),
        b"<?php $f=fn(int ...$r=1)=>$r;".as_slice(),
        b"<?php $f=function(&...$r){};".as_slice(),
        b"<?php $f=function($r,...$r){};".as_slice(),
        b"<?php $f=fn(...$this)=>1;".as_slice(),
    ] { assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}"); }
    let parameters=(0..MAX_ARGS).map(|i|format!("$p{i}=0")).collect::<Vec<_>>().join(",");
    let source=format!("<?php $f=fn({parameters},...$r)=>1;");
    assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
}

#[test]
fn exact_argument_budget_and_one_over() {
    let args=(0..MAX_ARGS).map(|i|i.to_string()).collect::<Vec<_>>().join(",");
    let expected=format!("{MAX_ARGS}|{MAX_ARGS}");
    let source=format!("<?php $f=fn(...$r)=>count($r);echo $f({args}),'|',call_user_func_array($f,[{args}]);");
    expect(source.as_bytes(),expected.as_bytes());
    let overflow=format!("<?php $f=fn(...$r)=>count($r);echo $f({args},0);");
    assert!(compile(overflow.as_bytes(), DEFAULT_LIMITS).is_err());
    let overflow=format!("<?php $f=fn(...$r)=>count($r);echo 'before';echo call_user_func_array($f,[{args},0]);");
    let program=compile(overflow.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let actual=program.run_capturing_output(DEFAULT_LIMITS,OUTPUT_LIMIT,mode);
        assert_eq!(actual.result.unwrap_err(),Error::ArgumentCount);
        assert_eq!(actual.output.as_slice(),b"before");
    }
}

#[test]
fn escaped_receiver_and_variadic_capture_survive_collection() {
    expect(b"<?php class Box48{public $v=40;public function make(){return fn(int ...$r):int=>$this->v+count($r);}}$o=new Box48();$f=$o->make();unset($o);$i=0;while($i<9000){$tmp=new Box48();++$i;}unset($tmp);echo $f(1,2);", b"42");
}

#[test]
fn captured_variadic_table_outlives_its_caller() {
    expect(b"<?php $make=function(...$r){return fn()=>$r[0];};$f=$make(42);unset($make);echo $f();", b"42");
}
