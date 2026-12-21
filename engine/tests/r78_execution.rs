#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile_with_php_diagnostics as compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
fn outputs(s: &str, expected: &[u8]) {
    let program = compile(s.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (outcome, fatal) =
            program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"case.php", true);
        assert!(fatal.is_none(), "{mode:?}: {fatal:?}");
        outcome.result.unwrap();
        assert_eq!(outcome.output, expected, "{mode:?}");
    }
}

#[test]
fn mixed_change() {
    outputs(
        r#"<?php class Cell{public mixed $v;} $c=new Cell();$c->v=71;echo $c->v;$c->v='hello';echo $c->v;"#,
        b"71hello",
    );
}

#[test]
fn mixed_sub() {
    outputs(
        r#"<?php class BaseRow{public mixed $v;}class SubRow extends BaseRow{public mixed $v;} $c=new SubRow();$c->v=3;echo $c->v;"#,
        b"3",
    );
}

#[test]
fn mixed_null() {
    outputs(
        r#"<?php class Cell{public mixed $v;} $c=new Cell();$c->v=null;var_dump($c->v);"#,
        b"NULL\n",
    );
}

#[test]
fn mixed_storage() {
    outputs(
        r#"<?php class Cell{public mixed $v;} $c=new Cell();$c->v=[1,3];$a=$c->v;$a[1]=8;echo $c->v[1],$a[1];"#,
        b"38",
    );
}

#[test]
fn true_field() {
    outputs(
        r#"<?php class Flag{public true $ok;} $f=new Flag();$f->ok=true;var_dump($f->ok);"#,
        b"bool(true)\n",
    );
}

#[test]
fn false_field() {
    outputs(
        r#"<?php class Flag{public false $ok;} $f=new Flag();$f->ok=false;var_dump($f->ok);"#,
        b"bool(false)\n",
    );
}

#[test]
fn null_true_field() {
    outputs(
        r#"<?php class Flag{public ?true $ok;} $f=new Flag();$f->ok=null;var_dump($f->ok);"#,
        b"NULL\n",
    );
}

#[test]
fn array_field() {
    outputs(
        r#"<?php class Cell{public array $v;} $c=new Cell();$c->v=[11,22];echo count($c->v);"#,
        b"2",
    );
}

#[test]
fn object_field() {
    outputs(
        r#"<?php class Item{public $id=5;}class Cell{public object $v;} $c=new Cell();$c->v=new Item();$i=$c->v;echo $i->id;"#,
        b"5",
    );
}

#[test]
fn mixed_after() {
    outputs(
        r#"<?php class Cell{public mixed $v;} $c=new Cell();$c->v=true;var_dump($c->v);"#,
        b"bool(true)\n",
    );
}
