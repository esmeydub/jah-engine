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
fn simple_binary() {
    outputs(
        r#"<?php $x=6;$y=&$x;echo ($x+2)*($y-3),$x%4;"#,
        "242".as_bytes(),
    );
}

#[test]
fn literal_method() {
    outputs(
        r#"<?php class C{function calc($x){return $x+2;}} $o=new C;echo $o->CALC(5);"#,
        "7".as_bytes(),
    );
}

#[test]
fn dynamic_method() {
    outputs(
        r#"<?php class C{function m(){return 5;}}$o=new C;$m='m';echo $o->$m();"#,
        "5".as_bytes(),
    );
}

#[test]
fn nested_reference() {
    outputs(
        r#"<?php class A{function m(&$x){$x=$x+1;return $x;}}$o=new A;$v=2;echo $o->m($v),$o->m($v);"#,
        "34".as_bytes(),
    );
}

#[test]
fn class_defaults() {
    outputs(
        r#"<?php class A{public static $x=1;}A::$x=7;$a=get_class_vars('A');echo $a['x'],A::$x;"#,
        "17".as_bytes(),
    );
}

#[test]
fn class_visibility() {
    outputs(
        r#"<?php class A{private $x=1;public $y=2;}echo count(get_class_vars('A'));"#,
        "1".as_bytes(),
    );
}

#[test]
fn static_order() {
    outputs(
        r#"<?php class A{static public $x=2,$y=3;public $z=1;}foreach(get_class_vars('A') as $v)echo $v;"#,
        "123".as_bytes(),
    );
}

#[test]
fn inherit_defaults() {
    outputs(
        r#"<?php class A{protected $x=4;public $y=2;}class B extends A{public $z=3;}foreach(get_class_vars('B') as $v)echo $v;"#,
        "32".as_bytes(),
    );
}
