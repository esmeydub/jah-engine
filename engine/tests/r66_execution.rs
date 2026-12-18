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
fn mask() {
    outputs(
        r#"<?php error_reporting(E_ALL);echo @error_reporting(),error_reporting();"#,
        b"443730719",
    );
}

#[test]
fn nested() {
    outputs(
        r#"<?php error_reporting(2);echo @@error_reporting(),error_reporting();"#,
        b"02",
    );
}

#[test]
fn local() {
    outputs(
        r#"<?php error_reporting(E_ALL);function f(){return @error_reporting();}echo f(),error_reporting();"#,
        b"443730719",
    );
}

#[test]
fn changed() {
    outputs(
        r#"<?php error_reporting(E_ALL);@error_reporting(E_WARNING);echo error_reporting();"#,
        b"2",
    );
}

#[test]
fn get() {
    outputs(
        r#"<?php class M{function __isset($k){echo "i";return $k=="x";}function __get($k){echo "g",$k;return 5;}function __set($k,$v){echo $k,$v;}}$o=new M;$k="x";echo $o->$k;"#,
        b"gx5",
    );
}

#[test]
fn fallback() {
    outputs(
        r#"<?php class M{function __isset($k){echo "i";return $k=="x";}function __get($k){echo "g",$k;return 5;}function __set($k,$v){echo $k,$v;}}$o=new M;$k="y";echo $o->$k??9;"#,
        b"i9",
    );
}

#[test]
fn present() {
    outputs(
        r#"<?php class M{function __isset($k){echo "i";return $k=="x";}function __get($k){echo "g",$k;return 5;}function __set($k,$v){echo $k,$v;}}$o=new M;$k="x";echo $o->$k??9;"#,
        b"igx5",
    );
}

#[test]
fn empty_key() {
    outputs(
        r#"<?php class M{function __isset($k){echo "i";return $k=="x";}function __get($k){echo "g",$k;return 5;}function __set($k,$v){echo $k,$v;}}$o=new M;$k="y";echo (int)empty($o->$k);"#,
        b"i1",
    );
}

#[test]
fn store() {
    outputs(
        r#"<?php class M{function __isset($k){echo "i";return $k=="x";}function __get($k){echo "g",$k;return 5;}function __set($k,$v){echo $k,$v;}}$o=new M;$k="z";$v=$o->$k=8;echo $v;"#,
        b"z88",
    );
}

#[test]
fn offset() {
    outputs(
        r#"<?php class Box implements ArrayAccess {public function offsetGet($k):mixed{echo "G",$k;return 7;}public function offsetExists($k):bool{echo "E";return $k==1;}public function offsetSet($k,$v):void{echo "S",$k,$v;}public function offsetUnset($k):void{echo "U",$k;}}$o=new Box;echo $o[1]??2;"#,
        b"EG17",
    );
}

#[test]
fn miss() {
    outputs(
        r#"<?php class Box implements ArrayAccess {public function offsetGet($k):mixed{echo "G",$k;return 7;}public function offsetExists($k):bool{echo "E";return $k==1;}public function offsetSet($k,$v):void{echo "S",$k,$v;}public function offsetUnset($k):void{echo "U",$k;}}$o=new Box;echo $o[3]??2;"#,
        b"E2",
    );
}

#[test]
fn delete() {
    outputs(
        r#"<?php class Box implements ArrayAccess {public function offsetGet($k):mixed{echo "G",$k;return 7;}public function offsetExists($k):bool{echo "E";return $k==1;}public function offsetSet($k,$v):void{echo "S",$k,$v;}public function offsetUnset($k):void{echo "U",$k;}}$o=new Box;unset($o[4]);"#,
        b"U4",
    );
}

#[test]
fn write() {
    outputs(
        r#"<?php class Box implements ArrayAccess {public function offsetGet($k):mixed{echo "G",$k;return 7;}public function offsetExists($k):bool{echo "E";return $k==1;}public function offsetSet($k,$v):void{echo "S",$k,$v;}public function offsetUnset($k):void{echo "U",$k;}}$o=new Box;$o[2]=3;"#,
        b"S23",
    );
}

#[test]
fn read() {
    outputs(
        r#"<?php class Box implements ArrayAccess {public function offsetGet($k):mixed{echo "G",$k;return 7;}public function offsetExists($k):bool{echo "E";return $k==1;}public function offsetSet($k,$v):void{echo "S",$k,$v;}public function offsetUnset($k):void{echo "U",$k;}}$o=new Box;echo $o[1];"#,
        b"G17",
    );
}

#[test]
fn exists() {
    outputs(
        r#"<?php class Box implements ArrayAccess {public function offsetGet($k):mixed{echo "G",$k;return 7;}public function offsetExists($k):bool{echo "E";return $k==1;}public function offsetSet($k,$v):void{echo "S",$k,$v;}public function offsetUnset($k):void{echo "U",$k;}}$o=new Box;echo (int)isset($o[1]);"#,
        b"E1",
    );
}

#[test]
fn numeric() {
    outputs(r#"<?php ${10}=4;echo ${"10"};"#, b"4");
}

#[test]
fn boolean() {
    outputs(r#"<?php ${true}=1;echo ${1};"#, b"1");
}

#[test]
fn combined() {
    outputs(
        r#"<?php class A{function __get($n){return $n;}function __toString(){return "a";}}$o=new A;echo $o;echo $o->x;"#,
        b"ax",
    );
}

#[test]
fn side_effect() {
    outputs(
        r#"<?php function f(){echo "a";}function g(){echo "b";}f(g());"#,
        b"ba",
    );
}
