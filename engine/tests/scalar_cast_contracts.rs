#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{binary,ArrayMode,Error,Op},Value,ByteString,DataError};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&str,m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn check(s:&str){for m in MODES{let(v,o)=run(s,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{s}");assert!(o.is_empty());}}
fn reject(s:&str,e:Error){for m in MODES{assert_eq!(run(s,m).unwrap_err(),e,"{s}");}}
#[test] fn explicit_boolean(){check("<?php return !(bool)'0' && (bool)'00' && !(bool)[] && (bool)[0] && (bool)new stdClass();");}
#[test] fn explicit_integer(){check("<?php return (int)-2.75===-2 && (integer)'02'===2 && (int)'-4.75'===-4 && (int)true===1 && (int)null===0;");}
#[test] fn explicit_float(){check("<?php return (float)'1e3'===1000.0 && (double)2===2.0 && (float)false===0.0 && (float)[1]===1.0;");for m in MODES{let(v,_)=run("<?php return (float)'-00';",m).unwrap();assert!(matches!(v,Value::Float(x) if x.to_bits()==(-0.0f64).to_bits()));}}
#[test] fn integer_boundaries(){check("<?php return (int)'9223372036854775807'===9223372036854775807 && (int)'9223372036854775808'===9223372036854775807 && (int)'-1e20'===(-9223372036854775807-1) && (int)'1e9999'===0 && (int)((-1)**0.5)===0;");}
#[test] fn string_conversion(){check("<?php return (string)true==='1' && (string)false==='' && (string)null==='' && (binary)(-9223372036854775807-1)==='-9223372036854775808';");}
#[test] fn concat_and_precedence(){check("<?php $a=10;$b=$a . true . null;return $b==='101' && (int)2.9**2===8 && (int)2.9+1.5===3.5;");}
#[test] fn compound_and_alias(){check("<?php $a=[12];$b=$a;$b[0].='x';$o=new stdClass();$o->x=true;$r=&$o->x;$r.=42;return $a[0]===12 && $b[0]==='12x' && $o->x==='142';");}
#[test] fn sharing_and_cow(){let s=ByteString::from_bytes(b"abc",8).unwrap();let v=binary(Op::Concat,&Value::Null,&Value::Bytes(s.share()),8).unwrap();assert!(matches!(v,Value::Bytes(ref b) if b.shares_storage(&s)));check("<?php $a='9';$b=(string)$a;$b.='x';$c=$a . null;$c.='y';return $a==='9' && $b==='9x' && $c==='9y';");}
#[test] fn standalone_limits(){let s=Value::Bytes(ByteString::from_bytes(b"abc",8).unwrap());assert_eq!(binary(Op::Concat,&s,&Value::Null,2).unwrap_err(),Error::Data(DataError::LimitExceeded));assert!(matches!(binary(Op::Concat,&s,&Value::Null,3).unwrap(),Value::Bytes(x) if x.limit()==3 && x.as_bytes()==b"abc"));}
#[test] fn pending_domains(){check("<?php return (string)1.5==='1.5';");for s in ["<?php return (string)[];"]{reject(s,Error::UnsupportedOperands);}}
#[test] fn lazy_and_call(){check("<?php function f($x){return (string)$x;}$i=0;$a=f(++$i);return $a==='1' && $i===1 && !(false && (string)1.5);");}
#[test] fn cumulative_shared_budget(){reject("<?php function f($x){return (string)$x;}$s='1';for($i=0;$i<20;$i++){$s.=$s;}for($i=0;$i<40;$i++){$r=f($s);$v=$s . null;}return 1;",Error::ResourceLimit);}

#[test] fn concat_paths_nested(){check("<?php $a=[[12]];$b=$a;$b[0][0].='x';$o=new stdClass();$o->x=$a;$o->x[0][0].=true;return $a[0][0]===12 && $b[0][0]==='12x' && $o->x[0][0]==='121';");}
#[test] fn concat_property_alias(){check("<?php $o=new stdClass();$o->x=true;$r=&$o->x;$o->x.=42;return $r==='142' && $o->x==='142';");}
#[test] fn concat_index_once(){check("<?php $a=['a','b'];$i=0;$a[$i++].='!';return $i===1 && $a[0]==='a!' && $a[1]==='b';");}
#[test] fn concat_rhs_before_fetch(){check("<?php function f(&$a,&$i){$a=['X','Y'];$i=1;return '!';}$a=['a','b'];$i=0;$a[$i].=f($a,$i);return $a[0]==='X' && $a[1]==='Y!';");check("<?php function f(&$o){$o=new stdClass();$o->x='Y';return '!';}$o=new stdClass();$o->x='X';$p=$o;$o->x.=f($o);return $o->x==='Y!' && $p->x==='X';");}
#[test] fn concat_path_limits(){reject("<?php $a=[];$a[0].='x';",Error::MissingArrayKey);reject("<?php $o=new stdClass();$o->x.='x';",Error::MissingProperty);reject("<?php $a=['x'];for($i=0;$i<20;$i++){$a[0].=$a[0];}$a[0].='x';",Error::Data(DataError::LimitExceeded));}
