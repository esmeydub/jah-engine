#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::ArrayMode,Value};
fn run(s:&[u8],m:ArrayMode)->Value{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap().0}
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
#[test] fn forward_default(){for mode in MODES{assert!(matches!(run(b"<?php return f(5);function f($a,$b=7){return $a+$b;}",mode),Value::Int(12)));}}
#[test] fn byref_required(){for mode in MODES{assert!(matches!(run(b"<?php function f(&$x,$n=5){$x+=$n;}$a=2;f($a);return $a;",mode),Value::Int(7)));}}
#[test] fn recursion(){for mode in MODES{assert!(matches!(run(b"<?php function f($n,$step=2){if($n<1){return 0;}return 1+f($n-$step);}return f(10);",mode),Value::Int(5)));}}
#[test] fn ternary_skip(){for mode in MODES{assert!(matches!(run(b"<?php return true ? 7 : 1/0;",mode),Value::Int(7)));}}
#[test] fn ternary_skip_true(){for mode in MODES{assert!(matches!(run(b"<?php return false ? 1/0 : 9;",mode),Value::Int(9)));}}
#[test] fn ternary_objects(){for mode in MODES{assert!(matches!(run(b"<?php $a=new stdClass();$a->x=3;$b=true?$a:new stdClass();$b->x=7;return $a->x;",mode),Value::Int(7)));}}
#[test] fn default_override(){for mode in MODES{assert!(matches!(run(b"<?php function f($x=3){return $x;}return f(9);",mode),Value::Int(9)));}}
#[test] fn ternary_precedence(){for mode in MODES{assert!(matches!(run(b"<?php return 1+2===3?8:9;",mode),Value::Int(8)));}}
#[test] fn ternary_cow(){for mode in MODES{assert!(matches!(run(b"<?php $a=[1];$b=true?$a:[2];$b[0]=7;return $a[0]*10+$b[0];",mode),Value::Int(17)));}}
#[test] fn ternary_short(){for mode in MODES{assert!(matches!(run(b"<?php return 5?:8;",mode),Value::Int(5)));}}
#[test] fn default_multiple(){for mode in MODES{assert!(matches!(run(b"<?php function f($a=3,$b=4){return $a*$b;}return f()+f(5)+f(5,6);",mode),Value::Int(62)));}}
#[test] fn ternary_side_effect(){for mode in MODES{assert!(matches!(run(b"<?php function f(&$a,$x=2){$a+=$x;return $a;}$a=0;$v=false?f($a,10):f($a);return $a*10+$v;",mode),Value::Int(22)));}}
#[test] fn invalid_syntax(){for s in [b"<?php function f($x=$y+2){}".as_slice(),b"<?php function f(&$x=1){}".as_slice(),b"<?php function f($x=1,$y){}".as_slice(),b"<?php function f($x,$y=1){} f();".as_slice(),b"<?php function f($x=1){} f(1,2);".as_slice(),b"<?php return true?1:2?3:4;".as_slice(),b"<?php return true?1:;".as_slice(),b"<?php return null??;".as_slice()]{assert!(compile(s,DEFAULT_LIMITS).is_err(),"{s:?}");}}
