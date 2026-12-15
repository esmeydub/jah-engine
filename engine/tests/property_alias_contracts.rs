#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Instruction as I,Error},ByteString,Value};
fn check(s:&str,n:i64){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let(v,o)=compile(s.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(x) if x==n),"{v:?}");assert!(o.is_empty());}}
#[test] fn from_property(){check("<?php $o=new stdClass();$o->x=1;$a=&$o->x;$a=9;return $o->x;",9);}
#[test] fn write_through(){check("<?php $o=new stdClass();$o->x=1;$a=&$o->x;$o->x=9;return $a;",9);}
#[test] fn bind_variable(){check("<?php $o=new stdClass();$a=1;$o->x=&$a;$o->x=5;return $a;",5);}
#[test] fn bind_property(){check("<?php $o=new stdClass();$p=new stdClass();$p->y=3;$o->x=&$p->y;$o->x=8;return $p->y;",8);}
#[test] fn unset_variable(){check("<?php $o=new stdClass();$o->x=1;$a=&$o->x;unset($a);$a=5;return $o->x;",1);}
#[test] fn param(){check("<?php function f(&$x){$x=$x+3;}$o=new stdClass();$o->x=2;f($o->x);return $o->x;",5);}
#[test] fn param_twice(){check("<?php function f(&$a,&$b){$a=9;$b=$b+2;}$o=new stdClass();$o->x=1;f($o->x,$o->x);return $o->x;",11);}
#[test] fn gc(){check("<?php function churn(){$i=0;while($i<70000){$x=new stdClass();$i=$i+1;}}$o=new stdClass();$p=new stdClass();$p->v=7;$o->x=&$p;unset($p);churn();return $o->x->v;",7);}
#[test] fn gc_cycle(){check("<?php function make(){$o=new stdClass();$o->x=&$o;return $o;}function churn(){$i=0;while($i<70000){$x=new stdClass();$i=$i+1;}}$a=make();$a->v=3;churn();return $a->x->v;",3);}
#[test] fn argument_snapshot(){check("<?php function f(&$a,$b){$a=$a+$b;}function g(&$x){$x=8;return 2;}$o=new stdClass();$o->x=1;f($o->x,g($o->x));return $o->x;",10);}
#[test] fn unset_detaches_only_property(){check("<?php $o=new stdClass();$o->x=1;$a=&$o->x;unset($o->x);$o->x=5;$a=8;return $a*10+$o->x;",85);}
#[test] fn validate_unreachable_property_alias(){let name=ByteString::from_bytes(b"x",1).unwrap();let p=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::PropertyAlias{dst:0,object:2,name}];assert_eq!(execution::execute(&p,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
