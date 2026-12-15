#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{execute,ArrayMode,Error,Instruction as I},ByteString,Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&str,mode:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode)}
fn check(s:&str,n:i64){for mode in MODES {let(v,o)=run(s,mode).unwrap();assert!(matches!(v,Value::Int(x) if x==n),"{v:?}");assert!(o.is_empty());}}
#[test] fn undefined_root(){check("<?php $a['x'][0]=5;return $a['x'][0];",5);}
#[test] fn null_and_missing_parents(){check("<?php $a=[null];$a[0]['x']=3;$a[1][]=4;return $a[0]['x']*10+$a[1][0];",34);}
#[test] fn reference_null_root(){check("<?php $a=null;$b=&$a;$b[0][0]=8;return $a[0][0];",8);}
#[test] fn unset_nested_cow(){check("<?php $a=[[1,2,3]];$b=$a;unset($b[0][1]);$b[0][]=4;return count($a[0])*100+count($b[0])*10+$b[0][3];",334);}
#[test] fn unset_missing_noop(){check("<?php $a=[null];$b=null;unset($a[0][1],$a[1][2],$b[0][1]);return count($a);",1);}
#[test] fn property_array_creation(){check("<?php $o=new stdClass();$o->a['x'][0]=7;$o->a['x'][]=8;return $o->a['x'][0]*10+$o->a['x'][1];",78);}
#[test] fn property_array_cow(){check("<?php $o=new stdClass();$a=[[1,2]];$o->a=$a;$o->a[0][0]=9;unset($o->a[0][1]);return $a[0][0]*100+$o->a[0][0]*10+count($o->a[0]);",191);}
#[test] fn property_reference_write_through(){check("<?php $o=new stdClass();$a=null;$o->a=&$a;$o->a[0][]=3;$o->a[0][]=8;unset($o->a[0][0]);return $a[0][1]*10+count($a[0]);",81);}
#[test] fn property_noop_unset(){check("<?php $o=new stdClass();unset($o->a[0][1]);$o->a=null;unset($o->a[0]);if($o->a===null){return 1;}return 0;",1);}
#[test] fn identity_gc(){check("<?php function churn(){$i=0;while($i<70000){$x=new stdClass();$i=$i+1;}}function make(){$o=new stdClass();$p=new stdClass();$p->v=7;$o->a[0][0]=$p;return $o;}$o=make();churn();return $o->a[0][0]->v;",7);}
#[test] fn invalid_path(){for m in MODES {assert_eq!(run("<?php $a=[1];$a[0][1]=2;",m).unwrap_err(),Error::UnsupportedOperands);assert_eq!(run("<?php $o=new stdClass();$o->a=1;unset($o->a[0]);",m).unwrap_err(),Error::UnsupportedOperands);assert_eq!(run("<?php $a=[1];unset($a[0][1]);",m).unwrap_err(),Error::UnsupportedOperands);}}
#[test] fn validate_unreachable(){let name=ByteString::from_bytes(b"a",1).unwrap();let p=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::PropertyArraySet{object:0,name,parents:vec![9],key:None,src:0}];assert_eq!(execute(&p,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);let p=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ArrayPathUnset{array:0,keys:vec![0,9]}];assert_eq!(execute(&p,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
