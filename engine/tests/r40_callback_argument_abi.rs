#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};

fn expect(source: &[u8], expected: &[u8]) {
    let module = compile(source, DEFAULT_LIMITS).expect("R40 fixture compilation");
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = module.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode)
            .expect("R40 fixture runtime");
        assert_eq!(output.as_slice(), expected, "mode: {mode:?}");
    }
}

#[test]
fn named_and_mixed_callback_tables_bind_by_formal_name() {
    expect(include_bytes!("../fixtures/r40/named_forwarding.php"), b"ABC123");
}

#[test]
fn methods_bind_formal_names_without_exposing_the_receiver_slot() {
    expect(include_bytes!("../fixtures/r40/methods_forwarding.php"), b"ABCD");
}

#[test]
fn invalid_name_order_and_arity_are_not_silently_accepted() {
    let inputs: &[&[u8]] = &[
        b"<?php function f($x, $y){echo $x;} call_user_func_array('f',['nope'=>1,'y'=>2]);",
        b"<?php function f($x, $y){echo $x;} call_user_func_array('f',['y'=>2,10=>1]);",
        b"<?php function f($x, $y){echo $x;} call_user_func_array('f',[11=>1,'x'=>2]);",
        b"<?php function f($x, $y){echo $x;} call_user_func_array('f',['x'=>1]);",
        b"<?php function f($x, $y){echo $x;} call_user_func_array('f',['X'=>1,'y'=>2]);",
        b"<?php function f(&$x){echo $x;} call_user_func_array('f',['x'=>1]);",
    ];
    for source in inputs {
        let module = compile(source, DEFAULT_LIMITS).expect("invalid argument must parse");
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            assert!(module.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).is_err(),
                "unexpected success: {source:?}, {mode:?}");
        }
    }
}
