#![forbid(unsafe_code)]
use php_rust_engine::{
    execution::{units, ArrayMode},
    ini::Settings,
};
fn outputs(s: &str, expected: &[u8]) {
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let path = std::env::current_dir().unwrap().join("case.php");
        for predict in [true, false] {
            let out = units::run_configured(
                s.as_bytes().to_vec(),
                path.clone(),
                mode,
                Settings::displayed(),
                predict,
                false,
            )
            .unwrap();
            assert_eq!(out, expected);
        }
    }
}

#[test]
fn request_class() {
    outputs(
        r#"<?php class Box{public $n=1; function add(){return ++$this->n;}} $b=new Box;echo $b->add();"#,
        "2".as_bytes(),
    );
}

#[test]
fn request_alias() {
    outputs(r#"<?php $a=1;$b=&$a;$b+=2;echo $a;"#, "3".as_bytes());
}

#[test]
fn request_closure() {
    outputs(
        r#"<?php $a=1;$f=function()use(&$a){return ++$a;};echo $f(),$f();"#,
        "23".as_bytes(),
    );
}

#[test]
fn request_generator() {
    outputs(
        r#"<?php function g(){yield 7;yield 4;}foreach(g() as $v)echo $v;"#,
        "74".as_bytes(),
    );
}

#[test]
fn request_shutdown() {
    outputs(
        r#"<?php register_shutdown_function(function(){echo 'b';});echo 'a';"#,
        "ab".as_bytes(),
    );
}

#[test]
fn request_array() {
    outputs(
        r#"<?php $a=[1,2];$b=$a;$b[1]=3;echo $a[1],$b[1];"#,
        "23".as_bytes(),
    );
}

#[test]
fn request_symbol() {
    outputs(
        r#"<?php const K='ok';function readK(){return K;}echo readK();"#,
        "ok".as_bytes(),
    );
}

#[test]
fn request_exception() {
    outputs(
        r#"<?php try{throw new Exception('x');}catch(Exception $e){echo $e->getMessage();}"#,
        "x".as_bytes(),
    );
}
