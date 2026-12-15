#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
fn check(src:&[u8],expected:i64,out:&[u8]){
 let p=compile(src,DEFAULT_LIMITS).unwrap();
 for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(n) if n==expected),"{v:?}");assert_eq!(o,out);}
}
#[test] fn strict(){check(b"<?php return match(1){'1'=>9,true=>8,1.0=>7,1=>6,default=>0};",6,b"");}
#[test] fn multi(){check(b"<?php return match(2){1,2,3=>10,default=>0};",10,b"");}
#[test] fn default_first(){check(b"<?php return match(3){default=>1,3=>9};",9,b"");}
#[test] fn default_middle(){check(b"<?php return match(4){1=>1,default=>8,3=>3};",8,b"");}
#[test] fn without_default(){check(b"<?php return match(5){5=>7};",7,b"");}
#[test] fn default_only(){check(b"<?php return match(5){default=>7,};",7,b"");}
#[test] fn duplicate_condition(){check(b"<?php return match(2){2=>6,2=>9,default=>0};",6,b"");}
#[test] fn lazy_conditions(){check(b"<?php return match(2){2,1/0=>7,1/0=>8,default=>1/0};",7,b"");}
#[test] fn lazy_result(){check(b"<?php return match(2){1=>1/0,2=>8,default=>1/0};",8,b"");}
#[test] fn subject_once(){check(b"<?php function f(&$x){$x++;return $x;}$x=0;$s=match(f($x)){2=>5,1=>8,default=>9};return $s*10+$x;",81,b"");}
#[test] fn subject_live(){check(b"<?php function f(&$x){$x=2;return 1;}$x=1;return match($x){f($x)=>10,2=>20,default=>30};",20,b"");}
#[test] fn condition_order(){check(b"<?php function f($x){echo $x;return $x;}return match(3){f(1),f(2)=>10,f(3),f(4)=>20,default=>f(5)};",20,b"123");}
#[test] fn default_effect(){check(b"<?php function f($x){echo $x;return $x;}return match(3){default=>f(9),f(1)=>10,f(2)=>20};",9,b"129");}
#[test] fn object_identity(){check(b"<?php $o=new stdClass();$p=new stdClass();$a=$o;return match($o){$p=>1,$a=>2,default=>3};",2,b"");}
#[test] fn array_result(){check(b"<?php $a=[7,8];$b=match(true){true=>$a,default=>[0]};$b[0]=9;return $a[0]*10+$b[0];",79,b"");}
#[test] fn nested(){check(b"<?php return match(1){1=>match(2){2=>3,default=>4},default=>0}+1;",4,b"");}
#[test] fn statement(){check(b"<?php function f($x){echo $x;return $x;}match(2){1=>f(1),2=>f(2)};return 9;",9,b"2");}
#[test] fn trailing(){check(b"<?php return match(2){1,2,=>7,default,=>0,};",7,b"");}
#[test] fn float(){check(b"<?php return match(2.0){2=>1,2.0=>2,default=>0};",2,b"");}
#[test] fn null(){check(b"<?php return match(null){false=>1,0=>2,null=>3,default=>0};",3,b"");}
#[test] fn binary(){check(b"<?php return match('\x00\xff'){'x'=>1,'\x00\xff'=>2,default=>0};",2,b"");}
#[test] fn object_result(){check(b"<?php $o=new stdClass();$o->x=4;$p=match(1){1=>$o};$p->x=8;return $o->x;",8,b"");}
#[test] fn conditional(){check(b"<?php return match(true){2<3=>8,default=>0}===8?9:0;",9,b"");}
#[test] fn recursive(){check(b"<?php function f($n){return match($n){0=>1,default=>$n*f($n-1)};}return f(5);",120,b"");}
#[test] fn invalid_match(){for s in [b"<?php return match(1){default=>1,default=>2};".as_slice(),b"<?php return match(1){1:2};",b"<?php return match(1){1=>};",b"<?php return match(1){1=>2 3=>4};"]{assert!(compile(s,DEFAULT_LIMITS).is_err());}}
#[test] fn unhandled_match(){for s in [b"<?php return match(1){2=>7};".as_slice(),b"<?php return match(1){};",b"<?php return match('a'){'b'=>7};"]{assert_eq!(compile(s,DEFAULT_LIMITS).unwrap().run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap_err(),Error::UnhandledMatch);}}
#[test] fn resource_limit(){let mut l=DEFAULT_LIMITS;l.steps=20;assert_eq!(compile(b"<?php while(true){$x=match(1){1=>2};}",l).unwrap().run(l,OUTPUT_LIMIT).unwrap_err(),Error::StepLimit);check(b"<?php return match([1]){[1]=>2,default=>0};",2,b"");}
