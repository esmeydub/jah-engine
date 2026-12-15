#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{self, ArrayMode, Error, Function, Instruction as I}, Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(src:&[u8],mode:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(src,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode)}
#[test] fn forward_calls_and_local_scope(){for mode in MODES{
 let (v,o)=run(b"<?php $x=99;echo PR_ADD(2,3),':',$x;return pr_add(4,5);function pr_add($a,$b){$x=$a+$b;return $x;}",mode).unwrap();assert!(matches!(v,Value::Int(9)));assert_eq!(o.as_slice(),b"5:99");
}}
#[test] fn recursion_and_mutual_recursion(){for mode in MODES{
 let (v,o)=run(b"<?php function fac($n){if($n<2){return 1;}return $n*fac($n-1);}function ev($n){if($n===0){return true;}return od($n-1);}function od($n){if($n===0){return false;}return ev($n-1);}echo ev(8);return fac(10);",mode).unwrap();assert!(matches!(v,Value::Int(3628800)));assert_eq!(o.as_slice(),b"1");
}}
#[test] fn array_arguments_are_by_value(){for mode in MODES{
 let (v,o)=run(b"<?php function change($a){$a[0]=99;$a[]=30;return $a;}$a=[10,20];$b=change($a);echo $a[0],':',$b[0],':',count($b);return count($a);",mode).unwrap();assert!(matches!(v,Value::Int(2)));assert_eq!(o.as_slice(),b"10:99:3");
}}
#[test] fn calls_share_output_and_return_null(){for mode in MODES{
 let (v,o)=run(b"<?php function say($a){echo $a;}function outer(){say('a');return say('b');}echo 'x';$v=outer();echo 'y';return $v;",mode).unwrap();assert!(matches!(v,Value::Null));assert_eq!(o.as_slice(),b"xaby");
}}
#[test] fn reject_invalid_declarations_and_calls(){for src in [b"<?php function f($x,$x){}".as_slice(),b"<?php function f(){}function F(){}",b"<?php function f($x){}f();",b"<?php f();",b"<?php function f(){function g(){}}",b"<?php if(true){function f(){}}",b"<?php function f(&$x){} f(1);",b"<?php function f($x=$y+2){}",b"<?php function class(){}",b"<?php function count(){}"]{assert!(compile(src,DEFAULT_LIMITS).is_err(),"{src:?}");}}
#[test] fn budgets_are_shared(){let src=b"<?php function f($x){if($x<1){return 0;}return f($x-1);}return f(20);";let mut l=DEFAULT_LIMITS;l.steps=30;assert_eq!(compile(src,l).unwrap().run(l,100).unwrap_err(),Error::StepLimit);let src=b"<?php function f(){return f();}return f();";assert_eq!(compile(src,DEFAULT_LIMITS).unwrap().run(DEFAULT_LIMITS,100).unwrap_err(),Error::CallDepth);let src=b"<?php function f(){echo 'abc';}f();f();";assert!(compile(src,DEFAULT_LIMITS).unwrap().run(DEFAULT_LIMITS,5).is_err());}
#[test] fn function_locals_do_not_inherit_caller(){assert_eq!(run(b"<?php function f(){return $x;}$x=4;return f();",ArrayMode::Contiguous).unwrap_err(),Error::UndefinedSlot);}
#[test] fn malformed_call_even_unreachable_and_cross_frame_jump(){let f=Function{code:vec![I::Return{src:0}],slots:1,params:1,ref_mask:0};let p=[I::Const{dst:0,value:Value::Int(0)},I::Return{src:0},I::Call{dst:0,function:0,args:vec![]}];assert_eq!(execution::execute_module(&p,1,&[f],DEFAULT_LIMITS,0,ArrayMode::Contiguous).unwrap_err(),Error::ArgumentCount);let f=Function{code:vec![I::Jump{target:1}],slots:0,params:0,ref_mask:0};let p=[I::Const{dst:0,value:Value::Int(0)},I::Return{src:0}];assert_eq!(execution::execute_module(&p,1,&[f],DEFAULT_LIMITS,0,ArrayMode::Contiguous).unwrap_err(),Error::InvalidTarget);assert_eq!(execution::execute(&[I::Call{dst:0,function:0,args:vec![]}],1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidFunction);}
#[test] fn slot_budget_across_frames(){let f=Function{code:vec![I::Call{dst:0,function:0,args:vec![]}],slots:4096,params:0,ref_mask:0};let p=[I::Call{dst:0,function:0,args:vec![]}];assert_eq!(execution::execute_module(&p,4096,&[f],DEFAULT_LIMITS,0,ArrayMode::Contiguous).unwrap_err(),Error::ResourceLimit);}
#[test] fn caller_iteration_survives_calls(){for mode in MODES{let (v,o)=run(b"<?php function sumarr($a){$s=0;foreach($a as $v){$s=$s+$v;}return $s;}$s=0;foreach([1,2,3] as $v){$s=$s+sumarr([$v,10]);}echo $s;return $s;",mode).unwrap();assert!(matches!(v,Value::Int(36)));assert_eq!(o.as_slice(),b"36");}}

#[test] fn constant_default_accepted_and_explicit_override_preserved(){for mode in MODES{
 let (v,o)=run(b"<?php function f($x=1+2){return $x;}echo f(),':',f(9);return f();",mode).unwrap();assert!(matches!(v,Value::Int(3)));assert_eq!(o.as_slice(),b"3:9");
}}
