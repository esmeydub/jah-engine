#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, compile_source_with_diagnostics, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
fn check(source: &str, expected: &str) {
    let p = compile(source.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, out) = p
            .run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .unwrap();
        assert_eq!(out, expected.as_bytes());
    }
}
fn fatal(source: &str, expected: &str) {
    let e = compile_source_with_diagnostics(source.as_bytes(), DEFAULT_LIMITS).unwrap_err();
    assert_eq!(
        e.declaration.unwrap().message.as_bytes(),
        expected.as_bytes()
    );
}
#[test]
fn private_owner() {
    check("<?php class Box { public private(set) int $x=1; function store(){ $this->x=7; } } $a=new Box(); try { $a->x=4; } catch(Error $e){ echo $e->getMessage(); } echo $a->x; $a->store(); echo $a->x;","Cannot modify private(set) property Box::$x from global scope17");
}
#[test]
fn protected_child() {
    check("<?php class P {protected(set) int $n=1;} class C extends P {function put(){ $this->n=3; }} $c=new C(); $c->put();echo $c->n;","3");
}
#[test]
fn denied_unset_preserves_value() {
    check("<?php class X {private(set) int $n=1;} $c=new X(); try{unset($c->n);}catch(Error $e){echo $e->getMessage();} echo $c->n;","Cannot unset private(set) property X::$n from global scope1");
}
#[test]
fn inherited_final() {
    fatal(
        "<?php class X{public private(set) int $a;} class Y extends X{public int $a;}",
        "Cannot override final property X::$a",
    );
}
#[test]
fn setter_must_not_widen_read_scope() {
    fatal(
        "<?php class X{protected public(set) int $a;}",
        "Visibility of property X::$a must not be weaker than set visibility",
    );
}
#[test]
fn hooks_require_unique_operations() {
    fatal(
        "<?php class X{public $a {get {} get {}}}",
        "Cannot redeclare property hook \"get\"",
    );
}
#[test]
fn valid_hook_does_not_enable_storage() {
    assert!(compile(
        b"<?php class X{public int $a { get => 1; }}",
        DEFAULT_LIMITS
    )
    .is_err());
}
#[test]
fn readonly_rules() {
    fatal(
        "<?php readonly class X{public $a;}",
        "Readonly property X::$a must have type",
    );
    fatal(
        "<?php class X{public readonly int $a=2;}",
        "Readonly property X::$a cannot have default value",
    );
}
#[test]
fn preserve_prior_notices() {
    let err = compile_source_with_diagnostics(
        b"<?php class _ {} interface int {} class Late {}",
        DEFAULT_LIMITS,
    )
    .unwrap_err();
    assert_eq!(err.prior_deprecations.len(), 1);
    assert!(err.prior_deprecations[0].0 < err.offset);
}
#[test]
fn untyped_rejected_in_plain_profile() {
    assert!(compile(b"<?php class X{private(set) $x;}", DEFAULT_LIMITS).is_err());
}
