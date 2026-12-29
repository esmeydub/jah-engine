use super::{source, PREFIX, SOURCE_LIMIT};
use crate::{
    execution::{units::with_worker, ArrayMode},
    ini::Settings,
};
#[test]
fn exact_budget() {
    let mut bytes = PREFIX.len() + 1;
    assert_eq!(source(b" ", &mut bytes).unwrap(), b"<?php  ");
    assert_eq!(bytes, 0);
    assert!(source(b"", &mut bytes).is_err());
}
#[test]
fn oversized_unit() {
    let mut bytes = SOURCE_LIMIT * 2;
    assert!(source(&vec![b' '; SOURCE_LIMIT], &mut bytes).is_err());
    assert_eq!(bytes, SOURCE_LIMIT * 2);
}
fn check(cases: &'static [(&'static str, &'static str)]) {
    with_worker(true, move |worker| {
        for (code, text) in cases {
            let result = worker.run_status(
                format!("<?php {code}").into_bytes(),
                "/tmp/unit.php".into(),
                ArrayMode::Contiguous,
                Settings::displayed(),
                true,
            )?;
            assert_eq!(result, (text.as_bytes().to_vec(), 0));
        }
        Ok(())
    })
    .unwrap();
}
#[test]
fn frame_effects() {
    check(&[(
        "function test(){ $x=4;echo eval('$x=8;return 2;'),$x;}test();",
        "28",
    )]);
}
#[test]
fn nested_context() {
    check(&[(
        "namespace A;echo eval('return __NAMESPACE__;'),__NAMESPACE__;",
        "A",
    )]);
}
#[test]
fn unwind() {
    check(&[("namespace B;try { eval('throw new Exception();'); } catch (\\Throwable $e){echo __NAMESPACE__;}","B")]);
}
#[test]
fn fresh_declarations() {
    check(&[
        ("eval('function val(){return 1;}');echo val();", "1"),
        ("eval('function val(){return 2;}');echo val();", "2"),
    ]);
}
