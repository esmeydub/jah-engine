#![forbid(unsafe_code)]
//! R47: fixed by-value closure formals and return contracts, in both array modes.
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{ArrayMode, MAX_ARGS}};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn expect(source: &[u8], output: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).expect("typed Closure must compile");
    for mode in MODES {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).expect("typed Closure must execute");
        assert_eq!(actual.as_slice(), output, "{mode:?}");
    }
}

#[test]
fn anonymous_scalar() {
    expect(include_bytes!("../fixtures/r47/anonymous_scalar.php"), include_bytes!("../fixtures/r47/anonymous_scalar.expected"));
}

#[test]
fn previous_return_rejection() {
    expect(include_bytes!("../fixtures/r47/previous_return_rejection.php"), include_bytes!("../fixtures/r47/previous_return_rejection.expected"));
}

#[test]
fn previous_arrow_rejection() {
    expect(include_bytes!("../fixtures/r47/previous_arrow_rejection.php"), include_bytes!("../fixtures/r47/previous_arrow_rejection.expected"));
}

#[test]
fn nullable_defaults() {
    expect(include_bytes!("../fixtures/r47/nullable_defaults.php"), include_bytes!("../fixtures/r47/nullable_defaults.expected"));
}

#[test]
fn scalar_union() {
    expect(include_bytes!("../fixtures/r47/scalar_union.php"), include_bytes!("../fixtures/r47/scalar_union.expected"));
}

#[test]
fn nested_capture() {
    expect(include_bytes!("../fixtures/r47/nested_capture.php"), include_bytes!("../fixtures/r47/nested_capture.expected"));
}

#[test]
fn receiver_and_type_scope() {
    expect(include_bytes!("../fixtures/r47/receiver_and_type_scope.php"), include_bytes!("../fixtures/r47/receiver_and_type_scope.expected"));
}

#[test]
fn array_snapshot() {
    expect(include_bytes!("../fixtures/r47/array_snapshot.php"), include_bytes!("../fixtures/r47/array_snapshot.expected"));
}

#[test]
fn object_identity() {
    expect(include_bytes!("../fixtures/r47/object_identity.php"), include_bytes!("../fixtures/r47/object_identity.expected"));
}

#[test]
fn callable_contract() {
    expect(include_bytes!("../fixtures/r47/callable_contract.php"), include_bytes!("../fixtures/r47/callable_contract.expected"));
}

#[test]
fn namespaced_contract() {
    expect(include_bytes!("../fixtures/r47/namespaced_contract.php"), include_bytes!("../fixtures/r47/namespaced_contract.expected"));
}

#[test]
fn namespaced_capture_import() {
    expect(include_bytes!("../fixtures/r47/namespaced_capture_import.php"), include_bytes!("../fixtures/r47/namespaced_capture_import.expected"));
}

#[test]
fn void_contract() {
    expect(include_bytes!("../fixtures/r47/void_contract.php"), include_bytes!("../fixtures/r47/void_contract.expected"));
}

#[test]
fn typed_rejection_does_not_run_body() {
    expect(b"<?php $f=function(int $n):int{echo 'body';return $n;}; echo 'before'; try{$f([]);}catch(TypeError $e){echo '|caught';} echo '|after';", b"before|caught|after");
}

#[test]
fn return_rejection_occurs_after_body_and_preserves_caller() {
    expect(b"<?php $f=function():int{echo 'body';return [];}; try{$f();}catch(TypeError $e){echo '|caught';} echo '|after';", b"body|caught|after");
}

#[test]
fn unsupported_abi_and_invalid_declarations_remain_closed() {
    for source in [
        b"<?php $f=function(int &$n):int{return $n;};".as_slice(),
        b"<?php $f=fn(int ...$n=1):array=>$n;".as_slice(),
        b"<?php $f=fn(int $this):int=>$this;".as_slice(),
        b"<?php $f=fn(int $x,int $x):int=>$x;".as_slice(),
        b"<?php $f=fn(int $x='bad'):int=>$x;".as_slice(),
        b"<?php $f=fn():void=>1;".as_slice(),
        b"<?php $f=function():int{return;};".as_slice(),
    ] { assert!(compile(source, DEFAULT_LIMITS).is_err(), "{source:?}"); }
}

#[test]
fn typed_fixed_arity_is_bounded() {
    let parameters=(0..MAX_ARGS).map(|i|format!("int $p{i}={i}")).collect::<Vec<_>>().join(",");
    let last=MAX_ARGS-1;
    let source=format!("<?php $f=fn({parameters}):int=>$p{last}; echo $f();");
    expect(source.as_bytes(), format!("{last}").as_bytes());
    let overflow=format!("<?php $f=fn({parameters},int $extra=0):int=>0;");
    assert!(compile(overflow.as_bytes(), DEFAULT_LIMITS).is_err());
}

#[test]
fn typed_receiver_survives_gc_pressure() {
    expect(b"<?php class Box47 {public $v=40; public function make(){return fn(int $x=2):int=>$this->v+$x;}} $o=new Box47();$f=$o->make();unset($o);$i=0;while($i<9000){$tmp=new Box47();++$i;}unset($tmp);echo $f();", b"42");
}
