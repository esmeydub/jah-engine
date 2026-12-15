#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn check(src:&[u8],expected:i64,stdout:&[u8]){let p=compile(src,DEFAULT_LIMITS).unwrap();for m in MODES{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap();assert!(matches!(v,Value::Int(x) if x==expected),"{v:?}");assert_eq!(o.as_slice(),stdout);}}
#[test] fn undefined(){check(b"<?php $a??=7;return $a;",7,b"");}
#[test] fn null(){check(b"<?php $a=null;$a??=8;return $a;",8,b"");}
#[test] fn false_zero(){check(b"<?php $a=false;$b=0;$a??=9;$b??=9;return $a===false&&$b===0?1:0;",1,b"");}
#[test] fn empty_string(){check(b"<?php $a='';$a??=9;return $a===''?1:0;",1,b"");}
#[test] fn lazy(){check(b"<?php $a=4;$a??=1/0;return $a;",4,b"");}
#[test] fn array_missing(){check(b"<?php $a=[];$a['x']??=7;return $a['x'];",7,b"");}
#[test] fn array_null(){check(b"<?php $a=[null];$a[0]??=8;return $a[0];",8,b"");}
#[test] fn array_present(){check(b"<?php $a=[0];$a[0]??=1/0;return $a[0];",0,b"");}
#[test] fn root_missing(){check(b"<?php $a[1]??=5;return $a[1];",5,b"");}
#[test] fn nested_missing(){check(b"<?php $a=[];$a[0]['x']??=6;return $a[0]['x'];",6,b"");}
#[test] fn nested_present(){check(b"<?php $a=[[false]];$a[0][0]??=1/0;return $a[0][0]===false?1:0;",1,b"");}
#[test] fn property_missing(){check(b"<?php $o=new stdClass();$o->x??=7;return $o->x;",7,b"");}
#[test] fn property_present(){check(b"<?php $o=new stdClass();$o->x=0;$o->x??=1/0;return $o->x;",0,b"");}
#[test] fn property_array(){check(b"<?php $o=new stdClass();$o->a[0]['x']??=8;return $o->a[0]['x'];",8,b"");}
#[test] fn alias(){check(b"<?php $a=null;$r=&$a;$r??=9;return $a;",9,b"");}
#[test] fn property_alias(){check(b"<?php $o=new stdClass();$a=null;$o->x=&$a;$o->x??=9;return $a;",9,b"");}
#[test] fn array_alias(){check(b"<?php $a=null;$r=&$a;$r[0]??=8;return $a[0];",8,b"");}
#[test] fn cow(){check(b"<?php $a=[null];$b=$a;$b[0]??=8;return $a[0]===null?$b[0]:0;",8,b"");}
#[test] fn key_once(){check(b"<?php function k(){echo 'K';return 0;}$a=[];$a[k()]??=7;return $a[0];",7,b"K");}
#[test] fn key_live(){check(b"<?php function f(&$k){$k=1;return 9;}$k=0;$a=[];$a[$k]??=f($k);return $a[1];",9,b"");}
#[test] fn root_live(){check(b"<?php function f(&$a){$a=[10];return 9;}$a=[];$a[0]??=f($a);return $a[0];",9,b"");}
#[test] fn object_live(){check(b"<?php function f(&$o){$o=new stdClass();return 9;}$o=new stdClass();$old=$o;$o->x??=f($o);return isset($old->x)?0:$o->x;",9,b"");}
#[test] fn for_update(){check(b"<?php $a=null;for($i=0;$i<3;$i++,$a??=7){}return $a;",7,b"");}
#[test] fn rhs_coalesce(){check(b"<?php $a??=$b??8;return $a;",8,b"");}
#[test] fn reject_missing_rhs(){assert!(compile(b"<?php $a??=;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_append(){assert!(compile(b"<?php $a[]??=1;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_property_append(){assert!(compile(b"<?php $o=new stdClass();$o->a[]??=1;",DEFAULT_LIMITS).is_err());}
#[test] fn expression(){check(b"<?php return ($a??=1);",1,b"");}
#[test] fn reject_object_offset(){let p=compile(b"<?php $o=new stdClass();$o[0]??=1;",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::UnsupportedOperands);}}
#[test] fn reject_string_offset(){let p=compile(b"<?php $a='a';$a[2]??=1;",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::UnsupportedOperands);}}
#[test] fn reject_ordinary_missing(){let p=compile(b"<?php $a=[];$a[0]??=$a[1];",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::MissingArrayKey);}}
#[test] fn reject_bad_key(){let p=compile(b"<?php $a=[];$a[[]]??=1;",DEFAULT_LIMITS).unwrap();for m in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap_err(),Error::InvalidArrayKey);}}
