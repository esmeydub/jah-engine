#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::ArrayMode,Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn check(src:&[u8],expected:i64,output:&[u8]){for mode in MODES{let (v,o)=compile(src,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(x) if x==expected));assert_eq!(o.as_slice(),output);}}
#[test] fn forward(){check(b"<?php return F(b:7,a:3);function f($a,$b){return $a*10+$b;}",37,b"");}
#[test] fn skip_optional(){check(b"<?php function f($a=1,$b=2,$c=3){return $a*100+$b*10+$c;}return f(c:9);",129,b"");}
#[test] fn mixed(){check(b"<?php function f($a,$b=2,$c=3){return $a*100+$b*10+$c;}return f(7,c:9);",729,b"");}
#[test] fn case_sensitive(){check(b"<?php function f($a,$A){return $a*10+$A;}return f(A:8,a:2);",28,b"");}
#[test] fn order(){check(b"<?php function g($x){echo $x;return $x;}function f($a,$b){return $a*10+$b;}return f(b:g(2),a:g(1));",12,b"21");}
#[test] fn byref(){check(b"<?php function f(&$a,$b=2){$a+=$b;}$x=3;f(b:9,a:$x);return $x;",12,b"");}
#[test] fn property(){check(b"<?php function f(&$x,$n=2){$x+=$n;}$o=new stdClass();$o->x=3;f(n:7,x:$o->x);return $o->x;",10,b"");}
#[test] fn alias_twice(){check(b"<?php function f(&$a,&$b){$a=9;$b+=2;}$x=1;f(b:$x,a:$x);return $x;",11,b"");}
#[test] fn byvalue_snapshot(){check(b"<?php function f($a,&$b){$b=9;return $a;}$x=2;$r=f(a:$x,b:$x);return $r*10+$x;",29,b"");}
#[test] fn arg_effect(){check(b"<?php function g(&$x){$x=8;return 2;}function f(&$a,$b){$a+=$b;}$x=1;f(a:$x,b:g($x));return $x;",10,b"");}
#[test] fn recursion(){check(b"<?php function f($n,$step=2){if($n<1){return 0;}return 1+f(step:$step,n:$n-$step);}return f(n:12);",6,b"");}
#[test] fn array_cow(){check(b"<?php function f($a,$x=4){$a[0]=$x;return $a[0];}$a=[1];$b=f(x:8,a:$a);return $a[0]*10+$b;",18,b"");}
#[test] fn object(){check(b"<?php function f($o,$n=4){$o->x=$n;}$o=new stdClass();f(n:8,o:$o);return $o->x;",8,b"");}
#[test] fn nested_ternary(){check(b"<?php function f($a,$b=4){return $a*10+$b;}return f(b:f(a:1),a:true?2:3);",34,b"");}
#[test] fn reject_invalid_named(){for src in [b"<?php function f($a=1){} f(b:2);".as_slice(),b"<?php function f($a){} f(a:1,a:2);".as_slice(),b"<?php function f($a,$b){} f(1,a:2);".as_slice(),b"<?php function f($a,$b){} f(b:2,1);".as_slice(),b"<?php function f($a,$b=1){} f(b:2);".as_slice(),b"<?php function f($a=1){} f(A:2);".as_slice(),b"<?php function f(&$a){} f(a:2);".as_slice(),b"<?php f(a:2);".as_slice()]{assert!(compile(src,DEFAULT_LIMITS).is_err());}}
