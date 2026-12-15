#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Instruction as I,Error},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn check(src:&[u8],expected:i64,stdout:&[u8]){let p=compile(src,DEFAULT_LIMITS).unwrap();for m in MODES{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap();assert!(matches!(v,Value::Int(x) if x==expected),"{v:?}");assert_eq!(o.as_slice(),stdout);}}
#[test] fn undefined(){check(b"<?php return $x??7;",7,b"");}
#[test] fn null(){check(b"<?php $x=null;return $x??8;",8,b"");}
#[test] fn false_zero(){check(b"<?php return (false??9)===false && (0??9)===0 ?1:0;",1,b"");}
#[test] fn empty_string(){check(b"<?php return (''??9)==='' ?1:0;",1,b"");}
#[test] fn isset_values(){check(b"<?php $a=false;$b=0;$c='';$d=[];return isset($a,$b,$c,$d)?1:0;",1,b"");}
#[test] fn isset_null(){check(b"<?php $a=null;return isset($a)||isset($b)?0:1;",1,b"");}
#[test] fn empty_values(){check(b"<?php $a='0';$b=[];$c=false;return empty($a)&&empty($b)&&empty($c)&&empty($d)?1:0;",1,b"");}
#[test] fn empty_nonempty(){check(b"<?php $a='00';$b=[0];return !empty($a)&&!empty($b)&&!empty(7)?1:0;",1,b"");}
#[test] fn array_present(){check(b"<?php $a=['x'=>[0]];return isset($a['x'][0])&&($a['x'][0]??9)===0?1:0;",1,b"");}
#[test] fn array_absent(){check(b"<?php $a=[];return $a['x'][0]??7;",7,b"");}
#[test] fn array_null(){check(b"<?php $a=['x'=>null];return !isset($a['x'])&&empty($a['x'][0])?1:0;",1,b"");}
#[test] fn array_root_missing(){check(b"<?php return $a[0][1]??5;",5,b"");}
#[test] fn property_present(){check(b"<?php $o=new stdClass();$o->x=0;return isset($o->x)&&empty($o->x)?1:0;",1,b"");}
#[test] fn property_missing(){check(b"<?php $o=new stdClass();return $o->x->y??6;",6,b"");}
#[test] fn mixed_path(){check(b"<?php $o=new stdClass();$p=new stdClass();$p->x=3;$o->a=[$p];return $o->a[0]->x??9;",3,b"");}
#[test] fn alias(){check(b"<?php $x=null;$r=&$x;$a=isset($r);$x=4;return !$a&&isset($r)?($r??9):0;",4,b"");}
#[test] fn property_alias(){check(b"<?php $o=new stdClass();$x=null;$o->x=&$x;$x=8;return $o->x??9;",8,b"");}
#[test] fn lazy_rhs(){check(b"<?php $x=5;return $x??(1/0);",5,b"");}
#[test] fn lazy_isset(){check(b"<?php function f(){echo 'bad';return 0;}$a=[];return isset($x,$a[f()])?0:1;",1,b"");}
#[test] fn key_effects(){check(b"<?php function k(){echo 'K';return 0;}$a=[];return $a[k()][k()]??7;",7,b"KK");}
#[test] fn right_assoc(){check(b"<?php $x=null;return $x??$y??9;",9,b"");}
#[test] fn precedence(){check(b"<?php return null??true?7:8;",7,b"");}
#[test] fn parentheses(){check(b"<?php $a=[];return ($a[0])??6;",6,b"");}
#[test] fn cow(){check(b"<?php $a=[1];$b=$a??[];$b[0]=7;return $a[0]*10+$b[0];",17,b"");}
#[test] fn malformed() { for src in [b"<?php return isset(1);".as_slice(),b"<?php $a=1;return isset($a+1);".as_slice(),b"<?php return isset();".as_slice(),b"<?php return empty();".as_slice(),b"<?php $a??=;".as_slice()] {assert!(compile(src,DEFAULT_LIMITS).is_err());}}
#[test] fn reject_ordinary_missing(){let p=compile(b"<?php $a=[];return $a[0];",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::MissingArrayKey);}}
#[test] fn reject_computed_missing(){let p=compile(b"<?php $a=[];return ($a[0]+1)??2;",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::MissingArrayKey);}}
#[test] fn reject_object_offset(){let p=compile(b"<?php $o=new stdClass();return $o[0]??2;",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::UnsupportedOperands);}}
#[test] fn reject_string_offset(){let p=compile(b"<?php $s='a';return isset($s['1.0']);",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::UnsupportedOperands);}}
#[test] fn reject_bad_key(){let p=compile(b"<?php $a=[];return isset($a[[]]);",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::InvalidArrayKey);}}
#[test] fn invalid_unreachable_presence(){let p=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::Presence{dst:1,src:99,empty:false}];assert_eq!(execution::execute(&p,2,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
#[test] fn invalid_unreachable_array(){let p=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::QuietArrayGet{dst:1,array:0,key:99}];assert_eq!(execution::execute(&p,2,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
#[test] fn numeric_and_general_same(){let mut p=vec![I::Presence{dst:1,src:0,empty:true},I::Return{src:1}];assert!(matches!(execution::execute(&p,2,DEFAULT_LIMITS).unwrap(),Value::Bool(true)));p.push(I::ObjectNew{dst:0});assert!(matches!(execution::execute(&p,2,DEFAULT_LIMITS).unwrap(),Value::Bool(true)));}
