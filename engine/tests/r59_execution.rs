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
fn exception_dispatch() {
    outputs("<?php function h($e){echo $e->getMessage();}set_exception_handler('h');throw new Exception('handled');",b"handled");
}
#[test]
fn shutdown_argument() {
    outputs(
        "<?php function done($s){echo $s;}register_shutdown_function('done','end');echo 'start';",
        b"startend",
    );
}
#[test]
fn last_alias() {
    outputs("<?php class A{public function __destruct(){echo 'd';}}$a=new A;$b=$a;unset($a);echo 'a';unset($b);echo 'b';",b"adb");
}
#[test]
fn handler_stack_is_bounded_per_request() {
    use php_rust_engine::execution::Error;
    let program = compile(
        b"<?php for($i=0;$i<33;$i++){set_exception_handler(null);}",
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
