#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,Op,binary},Value,PhpArray,ArrayKey};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&[u8],m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn check(s:&[u8]){for m in MODES{let(v,o)=run(s,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{s:?}");assert!(o.is_empty());}}
#[test] fn unordered_key_equality(){check(b"<?php $a=['x'=>1,'y'=>2];$b=['y'=>2,'x'=>1];return $a==$b && $a!==$b && $a<=$b && $a>=$b;");}
#[test] fn directional_order(){check(b"<?php $a=['x'=>1];$b=['y'=>1];return ($a<=>$b)===1 && ($b<=>$a)===1 && !($a<$b) && !($a>$b) && !($a<=$b) && !($a>=$b) && $a!=$b;");check(b"<?php $a=['x'=>1,'y'=>2];$b=['y'=>1,'x'=>2];return $a<$b && $a>$b;");}
#[test] fn cardinality_first(){check(b"<?php return [999]<[1,2] && [1,2]>[999] && [0=>null] != [1=>null];");}
#[test] fn nested_and_coercion(){check(b"<?php return [[1,'02'],['x'=>null]] == [[1.0,2],['x'=>false]] && [[1]]>[2];");}
#[test] fn mixed_scalars(){check(b"<?php return []==null && []==false && [0]==true && []>0 && []>'' && [1]>2.0 && [1]!=null;");}
#[test] fn identity_nan(){check(b"<?php $a=[(-1)**0.5];$b=$a;$c=$a+[];return $a==$b && $a<=$b && $a>=$b && $a!=$c && !($a<$c) && !($a>$c);");check(b"<?php $a=[(-1)**0.5];return [$a]==[$a];");}
#[test] fn representation_independence(){let mut a=PhpArray::new(8);let mut b=PhpArray::new_segmented(8);for i in 0..4 {a.append(Value::Int(i)).unwrap();b.append(Value::Int(i)).unwrap();}let k=ArrayKey::int(7);b.set(k.clone(),Value::Int(10)).unwrap();b.remove(&k).unwrap();let (a,b)=(Value::Array(a),Value::Array(b));assert!(matches!(binary(Op::LooseEq,&a,&b,1024).unwrap(),Value::Bool(true)));}
#[test] fn cow_and_alias(){check(b"<?php $a=[1];$b=$a;$r=&$b;$r[0]=2;return $a<$b && $a!= $b && $b==['2'];");}
#[test] fn function_and_short_circuit(){check(b"<?php function f($a,$b){return $a==$b;}return f([1],['01']) && !(false && ([1.0]==['word']));");}
#[test] fn unsupported_domains(){for m in MODES{assert!(matches!(run(b"<?php $o=new stdClass();$p=new stdClass();return [$o]==[$p];",m).unwrap().0,Value::Bool(true)));assert_eq!(run(b"<?php $o=new stdClass();return [$o]==[1];",m).unwrap_err(),Error::UnsupportedValue);assert!(matches!(run(b"<?php return [1.0]==['word'];",m).unwrap().0,Value::Bool(false)));}}
#[test] fn dag_budget(){for m in MODES{assert_eq!(run(b"<?php $a=[1];$b=[1];for($i=0;$i<22;$i++){$a=[$a,$a];$b=[$b,$b];}return $a==$b;",m).unwrap_err(),Error::ResourceLimit);}}
#[test] fn cumulative_shared_budget(){for m in MODES{assert_eq!(run(b"<?php $s='x';for($i=0;$i<20;$i++){$s.=$s;}$a=[$s];$b=[$s];for($i=0;$i<24;$i++){$c=$a===$b;$d=$a==$b;}return 1;",m).unwrap_err(),Error::ResourceLimit);assert_eq!(run(b"<?php function f($a,$b){return $a==$b;}$s='x';for($i=0;$i<20;$i++){$s.=$s;}$a=[$s];$b=[$s];for($i=0;$i<35;$i++){$c=f($a,$b);}return 1;",m).unwrap_err(),Error::ResourceLimit);}}
