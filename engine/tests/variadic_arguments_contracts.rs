#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::ArrayMode,Value};
fn check(src:&[u8],expected:i64,output:&[u8]){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,o)=compile(src,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(x) if x==expected));assert_eq!(o.as_slice(),output);}}
#[test] fn empty(){check(b"<?php function f(...$r){return count($r);}return f();",0,b"");}
#[test] fn positional(){check(b"<?php function f(...$r){return $r[0]*10+$r[1];}return f(3,7);",37,b"");}
#[test] fn fixed(){check(b"<?php function f($a,...$r){return $a*100+$r[0]*10+$r[1];}return f(2,3,4);",234,b"");}
#[test] fn default(){check(b"<?php function f($a=5,...$r){return $a*10+count($r);}return f();",50,b"");}
#[test] fn named(){check(b"<?php function f($a=5,...$r){return $a*100+$r['x']*10+$r['y'];}return f(y:3,x:7);",573,b"");}
#[test] fn mixed(){check(b"<?php function f($a,...$r){return $a*100+$r[0]*10+$r['x'];}return f(2,7,x:3);",273,b"");}
#[test] fn own_name(){check(b"<?php function f(...$r){return $r['r'];}return f(r:9);",9,b"");}
#[test] fn order(){check(b"<?php function g($x){echo $x;return $x;}function f($a,...$r){return $a*10+$r['x'];}return f(x:g(2),a:g(1));",12,b"21");}
#[test] fn byref_fixed(){check(b"<?php function f(&$a,...$r){$a+=$r[0];}$x=3;f( $x,7);return $x;",10,b"");}
#[test] fn snapshot(){check(b"<?php function g(&$x){$x=9;return 1;}function f(...$r){return $r[0]*10+$r[1];}$x=3;return f($x,g($x));",31,b"");}
#[test] fn cow(){check(b"<?php function f(...$r){$r[0][0]=9;return $r[0][0];}$a=[3];$b=f($a);return $a[0]*10+$b;",39,b"");}
#[test] fn object(){check(b"<?php function f(...$r){$o=$r[0];$o->x=8;}$o=new stdClass();$o->x=3;f($o);return $o->x;",8,b"");}
#[test] fn forward(){check(b"<?php return F(2,3);function f(...$r){return $r[0]*10+$r[1];}",23,b"");}
#[test] fn recursion(){check(b"<?php function f($n,...$r){if($n===0){return $r[0];}return f($n-1,$r[0]+1);}return f(5,2);",7,b"");}
#[test] fn fresh(){check(b"<?php function f(...$r){$r[]=4;return count($r);}$s=0;for($i=0;$i<5;$i++){$s+=f(1);}return $s;",10,b"");}
#[test] fn ordered_keys(){check(b"<?php function f(...$r){$s=0;foreach($r as $k=>$v){$s=$s*10+$v;echo $k;}return $s;}return f(2,4,b:6,a:8);",2468,b"01ba");}
#[test] fn reject_invalid_variadics(){for src in [b"<?php function f(&...$r){}".as_slice(),b"<?php function f(...$r,$x){}".as_slice(),b"<?php function f(...$r=1){}".as_slice(),b"<?php function f(...$r){} f(x:1,x:2);".as_slice(),b"<?php function f(...$r){} f(x:1,2);".as_slice(),b"<?php function f($a,...$r){} f(x:2);".as_slice(),b"<?php function f(...$r){} $a=[1];f(...$a);".as_slice(),b"<?php function f(...$r){} f(1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1);".as_slice(),b"<?php function f($r,...$r){}".as_slice()]{assert!(compile(src,DEFAULT_LIMITS).is_err());}}
