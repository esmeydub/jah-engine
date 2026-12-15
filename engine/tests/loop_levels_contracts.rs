#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,Instruction as I},Value};
fn check(src:&[u8],expected:i64,out:&[u8]){
 let p=compile(src,DEFAULT_LIMITS).unwrap();
 for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(n) if n==expected),"{v:?}");assert_eq!(o,out);}
}
#[test] fn break_two(){check(b"<?php $s=0;while(true){while(true){$s=7;break 2;}$s=99;}return $s;",7,b"");}
#[test] fn continue_for(){check(b"<?php $s=0;for($i=0;$i<4;$i++){while(true){$s+=$i;continue 2;}$s=99;}return $s;",6,b"");}
#[test] fn continue_do(){check(b"<?php $i=0;$s=0;do{$i++;foreach([1,2] as $v){$s+=$i;continue 2;}$s=99;}while($i<4);return $s;",10,b"");}
#[test] fn continue_foreach(){check(b"<?php $s=0;foreach([1,2,3] as $x){foreach([4,5] as $y){$s+=$x*10+$y;continue 2;}$s=99;}return $s;",72,b"");}
#[test] fn break_foreach(){check(b"<?php $a=[1,2];foreach($a as $x){foreach([3,4] as $y){break 2;}}$a[0]=8;return $a[0]*10+$x;",81,b"");}
#[test] fn break_three(){check(b"<?php $s=0;while(true){for(;;){foreach([4,5] as $v){$s=$v;break 3;}}}return $s;",4,b"");}
#[test] fn continue_three(){check(b"<?php $s=0;for($i=0;$i<3;$i++){foreach([1,2] as $x){do{$s+=$i+1;continue 3;}while(true);}}return $s;",6,b"");}
#[test] fn explicit_one(){check(b"<?php $s=0;foreach([1,2,3] as $x){if($x===1){continue 1;}if($x===3){break 1;}$s+=$x;}return $s;",2,b"");}
#[test] fn parenthesized(){check(b"<?php while(true){while(true){break (2);}}return 8;",8,b"");}
#[test] fn condition_list(){check(b"<?php $s=0;for($i=0;false,$i<4;$i++){$s+=$i;}return $s;",6,b"");}
#[test] fn condition_effect(){check(b"<?php function g(&$x){$x++;echo $x;return false;}$i=0;$s=0;for(;g($i),$i<4;){$s+=$i;}return $s;",6,b"1234");}
#[test] fn condition_last_false(){check(b"<?php $s=1;for(;true,false;){$s=99;}return $s;",1,b"");}
#[test] fn condition_no_truth(){check(b"<?php $s=0;$a=[1,2];for($i=0;$a,$i<3;$i++){$s+=$i;}return $s;",3,b"");}
#[test] fn function_loops(){check(b"<?php function f($n){foreach([1,2] as $v){while(true){return $n+$v;}}return 0;}return f(9);",10,b"");}
#[test] fn alias_loop(){check(b"<?php $s=0;$r=&$s;for($i=0;$i<4;$i++){foreach([1,2] as $x){$r+=$i;continue 2;}}return $s;",6,b"");}
#[test] fn after_cleanup(){check(b"<?php $a=[1,2];$s=0;for($i=0;$i<3;$i++){foreach($a as $x){foreach($a as $y){$s+=$x+$y;continue 3;}}}$a[0]=7;return $s*10+$a[0];",67,b"");}
#[test] fn invalid_levels(){for s in [b"<?php while(true){break 0;}".as_slice(),b"<?php while(true){continue -1;}",b"<?php while(true){break 1.0;}",b"<?php $n=1;while(true){break $n;}",b"<?php while(true){continue 2;}",b"<?php break 1;",b"<?php while(true){break 9999999999999999999999999999;}",b"<?php while(true){break 1+1;}",b"<?php for(;true,;){}"]{assert!(compile(s,DEFAULT_LIMITS).is_err(),"{s:?}");}}
#[test] fn fuel(){let mut l=DEFAULT_LIMITS;l.steps=32;assert_eq!(compile(b"<?php while(true){while(true){continue 2;}}",l).unwrap().run(l,OUTPUT_LIMIT).unwrap_err(),Error::StepLimit);}
#[test] fn bypassed_foreach_cleanup_ir(){
 let p=compile(b"<?php foreach([1] as $a){foreach([2] as $b){continue 2;}}",DEFAULT_LIMITS).unwrap();
 let code=p.instructions();let loops:Vec<_>=code.iter().enumerate().filter_map(|(i,op)|if let I::ForeachNext{snapshot,cursor,..}=op{Some((i,*snapshot,*cursor))}else{None}).collect();
 assert_eq!(loops.len(),2);let (outer,_,_)=loops[0];let (_,snap,cursor)=loops[1];
 assert!(code.windows(3).any(|w|matches!(w,[I::Clear{slot:a},I::Clear{slot:b},I::Jump{target}] if *a==snap && *b==cursor && *target==outer)));
}
