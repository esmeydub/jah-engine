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
fn append_cow() {
    outputs(
        r#"<?php $a=[1];$b=$a;echo array_push($a,2,3),count($b),$a[2];"#,
        b"313",
    );
}

#[test]
fn snapshot() {
    outputs(
        r#"<?php class A{private $x=1;public $y=4;} $o=new A;$a=get_object_vars($o);echo count($a),$a["y"];"#,
        b"14",
    );
}

#[test]
fn object_copy() {
    outputs(
        r#"<?php $a=["v"=>3];$o=(object)$a;$a["v"]=8;echo $o->v,$a["v"];"#,
        b"38",
    );
}

#[test]
fn object_identity() {
    outputs(
        r#"<?php $a=new stdClass;$o=(object)$a;echo (int)($o===$a);"#,
        b"1",
    );
}

#[test]
fn cast_null() {
    outputs(
        r#"<?php echo count((array)null),count((array)(object)null);"#,
        b"00",
    );
}

#[test]
fn cast_int() {
    outputs(r#"<?php $a=(array)7;echo $a[0];"#, b"7");
}

#[test]
fn numeric_keys() {
    outputs(
        r#"<?php $o=(object)[3=>"x"];foreach($o as $k=>$v){echo gettype($k),$k,$v;}"#,
        b"string3x",
    );
}

#[test]
fn cast_scalar() {
    outputs(r#"<?php $o=(object)9;echo $o->scalar;"#, b"9");
}

#[test]
fn property_loop() {
    outputs(
        r#"<?php $o=(object)["x"=>1];foreach($o as $v){echo $v;if($v==1){$o->y=2;}}"#,
        b"12",
    );
}

#[test]
fn first_last() {
    outputs(
        r#"<?php $a=[5=>3,"b"=>7];echo array_key_first($a),array_key_last($a),current($a);"#,
        b"5b3",
    );
}

#[test]
fn keys_order() {
    outputs(
        r#"<?php $a=["b"=>1,2=>3];$b=array_keys($a);echo $b[0],$b[1];"#,
        b"b2",
    );
}

#[test]
fn values_copy() {
    outputs(
        r#"<?php $a=["b"=>1,2=>3];$b=array_values($a);$b[0]=5;echo $a["b"],$b[0],$b[1];"#,
        b"153",
    );
}

#[test]
fn nan() {
    outputs(
        r#"<?php echo (int)is_nan(NAN),(int)is_infinite(INF),(int)is_finite(PHP_FLOAT_MAX);"#,
        b"111",
    );
}

#[test]
fn math() {
    outputs(
        r#"<?php echo floor(4.9),ceil(1.1),sqrt(9),cos(0);"#,
        b"4231",
    );
}

#[test]
fn domain() {
    outputs(
        r#"<?php echo (int)is_nan(sqrt(-1)),(int)is_nan(log(-1)),(int)is_infinite(log10(0));"#,
        b"111",
    );
}

#[test]
fn ascii() {
    outputs(
        r#"<?php echo strtoupper("aBc"),strtolower("Xa"),strval(2);"#,
        b"ABCxa2",
    );
}

#[test]
fn closure_method() {
    outputs(
        r#"<?php $f=function(){};echo (int)method_exists($f,"__invoke");"#,
        b"1",
    );
}
