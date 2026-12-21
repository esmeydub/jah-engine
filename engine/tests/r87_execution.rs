#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
    ini::Settings,
};
fn outputs(s: &str, expected: &[u8]) {
    let p = compile(s.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (out, fatal) = p.run_with_settings(
            DEFAULT_LIMITS,
            OUTPUT_LIMIT,
            mode,
            b"case.php",
            true,
            Some(Settings::displayed()),
        );
        assert!(fatal.is_none());
        out.result.unwrap();
        assert_eq!(out.output, expected);
    }
}

#[test]
fn quiet_text() {
    outputs(
        r#"<?php $s='xy';echo isset($s['absent'])?'yes':'no';"#,
        "no".as_bytes(),
    );
}

#[test]
fn quiet_chain() {
    outputs(
        r#"<?php $a=['v'=>'ab'];echo $a['v']['missing'][0]??'fallback';"#,
        "fallback".as_bytes(),
    );
}

#[test]
fn quiet_negative() {
    outputs(r#"<?php $s='xy';echo $s[-1]??'no';"#, "y".as_bytes());
}

#[test]
fn quiet_empty() {
    outputs(
        r#"<?php $s='ab';echo empty($s['absent'])?'yes':'no';"#,
        "yes".as_bytes(),
    );
}

#[test]
fn numeric_chr() {
    outputs(
        r#"<?php echo chr('65.0'),chr(66.0),chr('6.7e1');"#,
        "ABC".as_bytes(),
    );
}

#[test]
fn numeric_chr_wrap() {
    outputs(r#"<?php echo chr('321'),chr(-190.0);"#, "AB".as_bytes());
}

#[test]
fn float_key() {
    outputs(
        r#"<?php $a=[7,8];$a[1.0]=9;echo $a[0.0],$a[1];"#,
        "79".as_bytes(),
    );
}

#[test]
fn empty_write() {
    outputs(
        r#"<?php $s='abc';try{$s[2]='';}catch(Error $e){echo $e->getMessage();}echo $s;"#,
        "Cannot assign an empty string to a string offsetabc".as_bytes(),
    );
}

#[test]
fn false_contract() {
    outputs(
        r#"<?php class A{public false $v;} $a=new A;try{$a->v=true;}catch(TypeError $e){echo $e->getMessage();}"#,
        "Cannot assign true to property A::$v of type false".as_bytes(),
    );
}

#[test]
fn true_contract() {
    outputs(
        r#"<?php class A{public true $v;} $a=new A;try{$a->v=false;}catch(TypeError $e){echo $e->getMessage();}"#,
        "Cannot assign false to property A::$v of type true".as_bytes(),
    );
}
