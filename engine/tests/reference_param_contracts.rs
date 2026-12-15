#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{self, ArrayMode, Error, Function, Instruction as I}, Value};
fn check(src:&str,expected:i64){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,o)=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(n) if n==expected),"{v:?}");assert!(o.is_empty());}}
#[test] fn forward_reference(){check("<?php $x=3;BUMP($x);return $x;function bump(&$v){$v=$v+2;}",5);}
#[test] fn same_cell_twice(){check("<?php function f(&$a,&$b){$a=9;$b=$b+2;}$x=1;f($x,$x);return $x;",11);}
#[test] fn mixed_value_reference(){check("<?php function f($a,&$b){$b=9;return $a;}$x=2;$v=f($x,$x);return $v*10+$x;",29);}
#[test] fn forwarding_and_recursion(){check("<?php function a(&$x,$n){if($n>0){$x=$x+1;b($x,$n-1);}}function b(&$x,$n){a($x,$n);}$x=0;a($x,10);return $x;",10);}
#[test] fn unset_and_rebind_are_local(){check("<?php function f(&$x){$y=4;$x=&$y;$x=6;unset($x);$x=7;}$v=12;f($v);return $v;",12);}
#[test] fn undefined_reference_initialized(){check("<?php function f(&$x){if($x===null){$x=8;}}f($a);return $a;",8);}
#[test] fn object_replacement(){check("<?php function f(&$x){$x=new stdClass();$x->v=4;}$a=new stdClass();$a->v=7;$b=$a;f($a);return $a->v*10+$b->v;",47);}
#[test] fn gc_preserves_reference_arguments(){check("<?php function f(&$x){$i=0;while($i<70000){$o=new stdClass();$i=$i+1;}$x=$x+1;}$x=5;f($x);return $x;",6);}
#[test] fn reference_parameter_rejections(){for src in ["<?php function f(&$a){}f(1);","<?php function f(&$a){}$x=[[1]];f($x[0]);","<?php function f(&$a){}$x=1;f($x+1);","<?php function &f(){}"]{assert!(compile(src.as_bytes(),DEFAULT_LIMITS).is_err());}let p=compile(b"<?php function f(&$a){$a[0]=3;}$x=[1];f($x);return $x[0];",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,0).unwrap().0,Value::Int(3)));}
#[test] fn malformed_reference_mask_and_raw_argument(){let f=Function{code:vec![I::Return{src:0}],slots:1,params:1,ref_mask:2};let p=[I::Const{dst:0,value:Value::Int(1)},I::Call{dst:0,function:0,args:vec![0]},I::Return{src:0}];assert_eq!(execution::execute_module(&p,1,&[f],DEFAULT_LIMITS,0,ArrayMode::Contiguous).unwrap_err(),Error::InvalidProgram);let f=Function{code:vec![I::Return{src:0}],slots:1,params:1,ref_mask:1};assert_eq!(execution::execute_module(&p,1,&[f],DEFAULT_LIMITS,0,ArrayMode::Contiguous).unwrap_err(),Error::ReferenceArgument);}
