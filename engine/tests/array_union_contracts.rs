#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey,DataError,PhpArray,Value,compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,binary,Op}};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&[u8],m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn check(s:&[u8]){for m in MODES {let(v,o)=run(s,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{s:?}");assert!(o.is_empty());}}
#[test] fn order_and_priority(){check(b"<?php return ([2=>1,'a'=>null]+['a'=>9,2=>8,0=>3])===[2=>1,'a'=>null,0=>3];");}
#[test] fn copy_on_write(){check(b"<?php $a=[[1]];$b=[1=>[2]];$c=$a+$b;$c[0][0]=3;$c[1][0]=4;return $a===[[1]] && $b===[1=>[2]] && $c===[[3],[4]];");}
#[test] fn alias_and_function(){check(b"<?php function f(&$x){$x+=[1=>2];}$a=[1];$b=&$a;f($b);return $a===[1,2] && $b===$a;");}
#[test] fn identity_nan(){check(b"<?php $a=[(-1)**0.5];$b=$a;$c=$a+$a;$d=$a+[];$e=[]+$a;$a+=$b;return $a===$b && $a!==$c && $a!==$d && $a!==$e;");}
#[test] fn nested_identity(){check(b"<?php $a=[[(-1)**0.5]];$b=$a+[];return $a===$b;");}
#[test] fn append_cursor(){check(b"<?php $a=[1];$a[10]=2;unset($a[10]);$b=$a+[2];$b[]=3;return $b===[0=>1,11=>3];");check(b"<?php $b=[1];$b[20]=2;unset($b[20]);$a=[]+$b;$a[]=3;return $a===[1,3];");}
#[test] fn retained_segments(){let mut a=PhpArray::new_segmented(1024);for i in 0..512{a.append(Value::Int(i)).unwrap();}let b=Value::Array(a.share());let Value::Array(mut c)=binary(Op::Add,&Value::Array(a.share()),&b,1024).unwrap()else{panic!()};assert!(!a.shares_storage(&c));assert_eq!(a.shared_segments(&c),Some(2));c.set(ArrayKey::int(0),Value::Int(999)).unwrap();assert_eq!(a.shared_segments(&c),Some(1));assert!(matches!(a.get(&ArrayKey::int(0)),Some(Value::Int(0))));}
#[test] fn atomic_limit(){let mut a=PhpArray::new(1);a.append(Value::Int(1)).unwrap();let mut b=PhpArray::new(2);b.set(ArrayKey::int(1),Value::Int(2)).unwrap();assert_eq!(binary(Op::Add,&Value::Array(a.share()),&Value::Array(b),1024).unwrap_err(),Error::Data(DataError::LimitExceeded));assert_eq!(a.len(),1);}
#[test] fn rejected_scope(){for m in MODES {assert_eq!(run(b"<?php return [1]+2;",m).unwrap_err(),Error::UnsupportedValue);assert_eq!(run(b"<?php $a=[];$a[10]=2;unset($a[10]);return $a+[1];",m).unwrap_err(),Error::UnsupportedOperands);}}
#[test] fn cumulative_across_frames(){for m in MODES{assert_eq!(run(b"<?php function f($a,$b){return $a+$b;}$s='x';for($i=0;$i<16;$i++){$s.=$s;}$a=[$s=>1];$b=[$s=>2];for($i=0;$i<600;$i++){$c=f($a,$b);}",m).unwrap_err(),Error::ResourceLimit);}}
