#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile_with_php_diagnostics as compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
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
fn fill() {
    outputs(r#"<?php echo implode(",",array_fill(-2,3,"x"));"#, b"x,x,x");
}

#[test]
fn keys() {
    outputs(
        r#"<?php $a=array_fill_keys(["a",2],7);echo $a["a"],$a[2];"#,
        b"77",
    );
}

#[test]
fn combine() {
    outputs(
        r#"<?php $a=array_combine(["a","b"],[3,4]);echo $a["b"],$a["a"];"#,
        b"43",
    );
}

#[test]
fn slice() {
    outputs(
        r#"<?php echo implode(",",array_slice([1,2,3,4],-3,-1));"#,
        b"2,3",
    );
}

#[test]
fn preserve() {
    outputs(
        r#"<?php $a=array_slice([5=>"a",9=>"b"],1,null,true);echo $a[9];"#,
        b"b",
    );
}

#[test]
fn reverse() {
    outputs(
        r#"<?php $a=array_reverse(["x"=>"a",1,2]);echo $a["x"],$a[0],$a[1];"#,
        b"a21",
    );
}

#[test]
fn pop() {
    outputs(
        r#"<?php $a=[7,8];$b=$a;echo array_pop($a);$a[]=3;echo $a[1],$b[1];"#,
        b"838",
    );
}

#[test]
fn cursor() {
    outputs(
        r#"<?php $a=[4=>6,6=>7];unset($a[6]);array_pop($a);$a[]=9;echo array_key_last($a);"#,
        b"7",
    );
}

#[test]
fn shift() {
    outputs(
        r#"<?php $a=["a"=>3,6=>4,"z"=>8];echo array_shift($a),$a[0],$a["z"];"#,
        b"348",
    );
}

#[test]
fn unshift() {
    outputs(
        r#"<?php $a=[3];$b=$a;echo array_unshift($a,1,2),implode($a),count($b);"#,
        b"31231",
    );
}

#[test]
fn splice() {
    outputs(
        r#"<?php $a=[1,2,3,4];$r=array_splice($a,1,2,[9,8]);echo implode($r),implode($a);"#,
        b"231984",
    );
}

#[test]
fn alias() {
    outputs(
        r#"<?php $a=[1,2];$b=&$a;echo array_shift($b),$a[0];"#,
        b"12",
    );
}

#[test]
fn empty() {
    outputs(
        r#"<?php $a=[];echo (int)(array_pop($a)===null),(int)(array_shift($a)===null);"#,
        b"11",
    );
}

#[test]
fn insert() {
    outputs(
        r#"<?php $a=[1,3];array_splice($a,1,0,2);echo implode("-",$a);"#,
        b"1-2-3",
    );
}

#[test]
fn replace() {
    outputs(r#"<?php echo str_replace("aa","b","aaaana");"#, b"bbna");
}

#[test]
fn replace_array() {
    outputs(
        r#"<?php $a=str_replace("a","B",["v"=>"axa"]);echo $a["v"];"#,
        b"BxB",
    );
}

#[test]
fn substr() {
    outputs(r#"<?php echo substr("abcde",-4,-1);"#, b"bcd");
}

#[test]
fn diff() {
    outputs(r#"<?php echo implode(array_diff([1,2,3],[2]));"#, b"13");
}

#[test]
fn intersect() {
    outputs(
        r#"<?php echo implode(array_intersect([1,2,3],[2,3],[3]));"#,
        b"3",
    );
}

#[test]
fn gc_flags() {
    outputs(
        r#"<?php gc_disable();echo (int)gc_enabled();gc_enable();echo (int)gc_enabled();"#,
        b"01",
    );
}

#[test]
fn spread() {
    outputs(
        r#"<?php function a(...$xs){return count($xs);} $b=array_fill(0,200,8);echo a(...$b,...$b);"#,
        b"400",
    );
}

#[test]
fn trace() {
    outputs(
        r#"<?php function f($n){$a=debug_backtrace();echo $a[0]["function"],$a[0]["args"][0];}f(7);"#,
        b"f7",
    );
}

#[test]
fn trace_limit() {
    outputs(
        r#"<?php function f(){echo count(debug_backtrace(0,1));}function g(){f();}g();"#,
        b"1",
    );
}

#[test]
fn trace_ignore() {
    outputs(
        r#"<?php function f($x){$a=debug_backtrace(2);echo count($a[0]);}f(7);"#,
        b"3",
    );
}
