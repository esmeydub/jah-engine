use super::{jumps::destination, label};
use crate::{
    compiler::units::scan,
    execution::{units::with_worker, ArrayMode},
    ini::Settings,
};
#[test]
fn valid_names() {
    assert!(label("_loop2") && label("salida"));
    assert!(!label("9") && !label("$x") && !label(""));
}
#[test]
fn scoped_target() {
    let tokens = scan(
        b"<?php while (true) { hidden: echo 1; } try { visible: echo 2; } finally {}",
    )
    .unwrap();
    assert!(destination(&tokens, "hidden", &mut 1024, 0).unwrap().is_none());
    assert!(destination(&tokens, "visible", &mut 1024, 0).unwrap().is_some());
}
#[test]
fn duplicate_target() {
    let tokens = scan(b"<?php again: echo 1; again: echo 2;").unwrap();
    assert!(destination(&tokens, "again", &mut 1024, 0).is_err());
}
#[test]
fn status_is_request_local() {
    with_worker(true, |worker| {
        for (code, status, body) in [
            ("<?php echo 'a'; exit(23); echo 0;", 23, "a"),
            ("<?php echo 'b';", 0, "b"),
            ("<?php die('c');", 0, "c"),
        ] {
            let result = worker.run_status(
                code.as_bytes().to_vec(),
                "/tmp/unit.php".into(),
                ArrayMode::Contiguous,
                Settings::displayed(),
                true,
            )?;
            assert_eq!(result, (body.as_bytes().to_vec(), status));
        }
        Ok(())
    })
    .unwrap();
}
#[test]
fn unresolved_jump() {
    let result = super::super::run(
        b"<?php goto nowhere;".to_vec(),
        "/tmp/unit.php".into(),
        ArrayMode::Segmented,
        Settings::displayed(),
    );
    assert!(result.unwrap_err().contains("unresolved"));
}
#[test]
fn bounded_backward_jump() {
    let result = super::super::run(
        b"<?php $i=0; start: $i++; if($i<3){goto start;} echo $i;".to_vec(),
        "/tmp/unit.php".into(),
        ArrayMode::Contiguous,
        Settings::displayed(),
    );
    assert_eq!(result.unwrap(), b"3");
}
