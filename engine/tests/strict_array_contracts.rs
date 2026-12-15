#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,binary,Op},Value,PhpArray,ArrayKey};
fn check(src:&[u8],expected:i64){let p=compile(src,DEFAULT_LIMITS).unwrap();for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(n) if n==expected),"{v:?}");assert!(o.is_empty());}}
#[test] fn empty(){check(b"<?php return []===[]?1:0;",1);}
#[test] fn packed(){check(b"<?php return [1,2,3]===[1,2,3]?1:0;",1);}
#[test] fn length(){check(b"<?php return [1]!==[1,2]?1:0;",1);}
#[test] fn order(){check(b"<?php return ['a'=>1,'b'=>2]!==['b'=>2,'a'=>1]?1:0;",1);}
#[test] fn key_type(){check(b"<?php return [1=>7]!==['01'=>7]?1:0;",1);}
#[test] fn key_normalization(){check(b"<?php return ['1'=>7]===[1=>7]?1:0;",1);}
#[test] fn values_type(){check(b"<?php return [1]!==[1.0]?1:0;",1);}
#[test] fn false_type(){check(b"<?php return [false]!==[0]?1:0;",1);}
#[test] fn nested(){check(b"<?php return [[1],['x'=>[2,3]]] === [[1],['x'=>[2,3]]]?1:0;",1);}
#[test] fn nested_diff(){check(b"<?php return [[1,2]]!==[[1,3]]?1:0;",1);}
#[test] fn cow(){check(b"<?php $a=[1,2];$b=$a;$b[1]=3;return $a!==$b?1:0;",1);}
#[test] fn shared(){check(b"<?php $a=[1,2];$b=$a;return $a===$b?1:0;",1);}
#[test] fn promotion(){check(b"<?php $a=[1,2];$a[3]=4;unset($a[3]);$b=[1,2];return $a===$b?1:0;",1);}
#[test] fn object_same(){check(b"<?php $o=new stdClass();$a=[$o];$b=[$o];return $a===$b?1:0;",1);}
#[test] fn object_distinct(){check(b"<?php $o=new stdClass();$p=new stdClass();$o->x=1;$p->x=1;return [$o]!==[$p]?1:0;",1);}
#[test] fn object_cycle(){check(b"<?php $o=new stdClass();$o->a=[$o];$a=[$o];$b=[$o];return $a===$b?1:0;",1);}
#[test] fn array_scalar(){check(b"<?php return []!==null && []!==false && []!==0 ?1:0;",1);}
#[test] fn array_object(){check(b"<?php $o=new stdClass();return $o!==[] && []!==$o?1:0;",1);}
#[test] fn alias(){check(b"<?php $a=[1];$r=&$a;$b=[1];$r[]=2;return $a!==$b?1:0;",1);}
#[test] fn function(){check(b"<?php function f($a,$b){return $a===$b;}return f([1],[1])?1:0;",1);}
#[test] fn match_array(){check(b"<?php return match([1]){[1]=>2,default=>0};",2);}
#[test] fn match_order(){check(b"<?php return match(['a'=>1,'b'=>2]){['b'=>2,'a'=>1]=>1,['a'=>1,'b'=>2]=>2,default=>0};",2);}
#[test] fn binary_keys(){check(b"<?php return ['\x00\xff'=>'\x00\x80']===['\x00\xff'=>'\x00\x80']?1:0;",1);}
#[test] fn negative_zero(){check(b"<?php return [-0.0]===[0.0]?1:0;",1);}
#[test] fn dag_budget(){let p=compile(b"<?php $a=[1];$b=[1];for($i=0;$i<22;$i++){$a=[$a,$a];$b=[$b,$b];}return $a===$b;",DEFAULT_LIMITS).unwrap();for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test] fn byte_budget(){let p=compile(b"<?php $s='a';for($i=0;$i<20;$i++){$s.=$s;}$a=[$s,$s,$s,$s,$s];$b=[$s,$s,$s,$s,$s];return $a===$b;",DEFAULT_LIMITS).unwrap();for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test] fn cumulative(){let p=compile(b"<?php $s='a';for($i=0;$i<20;$i++){$s.=$s;}$a=[$s];$b=[$s];for($i=0;$i<70;$i++){$x=$a===$b;}return 1;",DEFAULT_LIMITS).unwrap();for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test] fn representation_independent(){let mut a=PhpArray::new(8);let mut b=PhpArray::new_segmented(8);for i in 0..4 {a.append(Value::Int(i)).unwrap();b.append(Value::Int(i)).unwrap();}a.set(ArrayKey::int(7),Value::Int(1)).unwrap();a.remove(&ArrayKey::int(7)).unwrap();assert!(matches!(binary(Op::StrictEq,&Value::Array(a),&Value::Array(b),8).unwrap(),Value::Bool(true)));}
