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
fn group_destructuring() {
    outputs(r#"<?php list($x,$y)=[3,5];echo $x+$y;"#, "8".as_bytes());
}

#[test]
fn empty_nested_groups() {
    outputs(
        r#"<?php function plain(){return [];}function g(){yield count(plain());}echo g()->current();"#,
        "0".as_bytes(),
    );
}

#[test]
fn non_ascii_literals() {
    outputs(
        r#"<?php function cafe($a){yield $a.'é';}echo cafe('niño')->current();"#,
        "niñoé".as_bytes(),
    );
}

#[test]
fn numeric_spans() {
    outputs(
        r#"<?php function f(){yield 1_024+12;}echo f()->current();"#,
        "1036".as_bytes(),
    );
}

#[test]
fn literal_prefix() {
    outputs(
        r#"<?php function f(){yield b"abc";}echo f()->current();"#,
        "abc".as_bytes(),
    );
}

#[test]
fn interpolation_groups() {
    outputs(
        r#"<?php function f($n){yield "foo{$n}bar";}echo f(5)->current();"#,
        "foo5bar".as_bytes(),
    );
}

#[test]
fn nested_globals() {
    outputs(
        r#"<?php $a=7;function f(){global $a;$a++;yield $a;}echo f()->current(),$a;"#,
        "88".as_bytes(),
    );
}

#[test]
fn group_precedence() {
    outputs(
        r#"<?php function f($a){return ($a+1)*($a-1);}function seq(){yield f(4);yield f(2);}foreach(seq() as $n){echo $n;}"#,
        "153".as_bytes(),
    );
}

#[test]
fn empty_args_arrow() {
    outputs(r#"<?php $a=fn()=>42;echo $a();"#, "42".as_bytes());
}

#[test]
fn arrow_with_captures() {
    outputs(
        r#"<?php $n=5;$a=fn($x)=>($x+$n)*2;echo $a(4);"#,
        "18".as_bytes(),
    );
}

#[test]
fn bracket_method() {
    outputs(
        r#"<?php class C{function go($a){return $a[0];}}function gen(){yield new C();}foreach(gen() as $o){echo $o->go([7]);}"#,
        "7".as_bytes(),
    );
}

#[test]
fn empty_groups_in_generator() {
    outputs(
        r#"<?php function g(){if(true){}foreach([] as $i){}yield 7;}echo g()->current();"#,
        "7".as_bytes(),
    );
}

#[test]
fn sparse_comments() {
    outputs(
        r#"<?php /*aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa*/function g(){yield "ok";}echo g()->current();"#,
        "ok".as_bytes(),
    );
}

#[test]
fn reentry_same_site() {
    outputs(
        r#"<?php class C{function add($a){return $a+1;}}function f($c,$n){if($n==0){return 1;}return $c->add(f($c,$n-1));}function g(){yield f(new C(),5);}echo g()->current();"#,
        "6".as_bytes(),
    );
}

#[test]
fn receiver_recovery() {
    outputs(
        r#"<?php class One { function add(&$s){$s+=1;} }
class Two { function add(&$s){$s+=2;} }
class Three { function add(&$s){$s+=3;} }
class Four { function add(&$s){$s+=4;} }
function streamItems($a, $b, $c, $d) {
    for ($i=0; $i<20; $i++) {
        yield $a;
        yield $b;
        yield $c;
    }
    for ($i=0; $i<20; $i++) { yield $d; }
}
$total=0;
foreach (streamItems(new One(),new Two(),new Three(),new Four()) as $obj) {
    $obj->add($total);
}
echo $total;
"#,
        "200".as_bytes(),
    );
}

#[test]
fn mixed_binding_churn() {
    outputs(
        r#"<?php class A{function step(&$v){$v++;}}class B{function step($v){$v++;}}class C{function step(&$v){$v+=2;}}function seq($a,$b,$c){for($i=0;$i<24;$i++){yield $a;yield $b;yield $c;}}$n=0;foreach(seq(new A(),new B(),new C()) as $o){$o->step($n);}echo $n;"#,
        "72".as_bytes(),
    );
}
