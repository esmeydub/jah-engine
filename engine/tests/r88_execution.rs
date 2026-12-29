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
fn spread_array() {
    outputs(
        r#"<?php function stream(){yield 8=>7;yield 2=>3;} $a=[1,...stream()];echo $a[0],$a[1],$a[2];"#,
        "173".as_bytes(),
    );
}

#[test]
fn spread_replace() {
    outputs(
        r#"<?php function stream(){yield 'k'=>7;yield 'k'=>3;} $a=[...stream()];echo $a['k'];"#,
        "3".as_bytes(),
    );
}

#[test]
fn spread_stop() {
    outputs(
        r#"<?php function stream(){yield []=>7;echo 'late';}try{$a=[...stream()];}catch(Error $e){echo $e->getMessage();}"#,
        "Keys must be of type int|string during array unpacking".as_bytes(),
    );
}

#[test]
fn spread_call() {
    outputs(
        r#"<?php function take(...$a){echo $a[0],$a[1];}function stream(){yield 1;yield 2;}take(...stream());"#,
        "12".as_bytes(),
    );
}

#[test]
fn spread_bad_call() {
    outputs(
        r#"<?php function take(...$a){echo 'late';}function stream(){yield 2.5=>1;}try{take(...stream());}catch(Error $e){echo $e->getMessage();}"#,
        "Keys must be of type int|string during argument unpacking".as_bytes(),
    );
}

#[test]
fn spread_throw() {
    outputs(
        r#"<?php function take(...$a){echo 'late';}function stream(){yield 1;throw new Exception('halt');}try{take(...stream());}catch(Exception $e){echo $e->getMessage();}"#,
        "halt".as_bytes(),
    );
}
