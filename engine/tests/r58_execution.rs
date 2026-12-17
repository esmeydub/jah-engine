#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
fn outputs(s: &str, expected: &[u8]) {
    let program = compile(s.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, bytes) = program
            .run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .unwrap();
        assert_eq!(bytes, expected, "{mode:?}");
    }
}
#[test]
fn named_handler_and_restore() {
    outputs("<?php function h($n,$msg){echo $n,$msg;}var_dump(set_error_handler('h'));trigger_error('x');var_dump(restore_error_handler());",b"NULL\n1024xbool(true)\n");
}
#[test]
fn handler_throws_and_can_be_reentered_after_catch() {
    outputs("<?php set_error_handler(function($n,$m){throw new Exception($m);});try{echo $v;}catch(Exception $e){echo $e->getMessage();}try{trigger_error('!');}catch(Exception $e){echo $e->getMessage();}",b"Undefined variable $v!");
}
#[test]
fn handler_stack_is_bounded_per_request() {
    use php_rust_engine::execution::Error;
    let program = compile(
        b"<?php for($i=0;$i<33;$i++){set_error_handler(null);}",
        DEFAULT_LIMITS,
    )
    .unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        assert!(matches!(
            program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode),
            Err(Error::ResourceLimit)
        ));
    }
}
#[test]
fn closure_capture_survives_installation() {
    outputs("<?php $x=0;set_error_handler(function()use(&$x){$x++;});trigger_error('x');trigger_error('y');echo $x;",b"2");
}
