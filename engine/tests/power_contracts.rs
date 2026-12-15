#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,Op,binary},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn integer(src:&[u8],expected:i64){for mode in MODES{let (v,o)=compile(src,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(x) if x==expected),"{v:?}");assert!(o.is_empty());}}
#[test] fn associativity(){integer(b"<?php return 2**3**2;",512);integer(b"<?php return (2**3)**2;",64);}
#[test] fn precedence(){integer(b"<?php return -2**2;",-4);integer(b"<?php return (-2)**3;",-8);integer(b"<?php return ~2**3;",-9);}
#[test] fn updates(){integer(b"<?php $x=2;$r=&$x;$r**=3;return $x;",8);}
#[test] fn exact_int_range(){for base in -10_i64..=10{for exp in 0_u32..=30{if let Some(expected)=base.checked_pow(exp){assert!(matches!(binary(Op::Pow,&Value::Int(base),&Value::Int(i64::from(exp)),0).unwrap(),Value::Int(x) if x==expected));}}}}
#[test] fn overflow_and_limits(){for (a,b,expected) in [(2,63,9223372036854775808.0_f64),(-2,65,-36893488147419103232.0_f64),(2,1024,f64::INFINITY)]{assert!(matches!(binary(Op::Pow,&Value::Int(a),&Value::Int(b),0).unwrap(),Value::Float(x) if x.to_bits()==expected.to_bits()));}integer(b"<?php return (-2)**63;",i64::MIN);integer(b"<?php return (-1)**9223372036854775807;",-1);}
#[test] fn floats(){for (a,b,expected) in [(2.0,3.0,8.0_f64),(2.0,-3.0,0.125),(-0.0,3.0,-0.0),(2.0,-2000.0,0.0)]{assert!(matches!(binary(Op::Pow,&Value::Float(a),&Value::Float(b),0).unwrap(),Value::Float(x) if x.to_bits()==expected.to_bits()));}assert!(matches!(binary(Op::Pow,&Value::Float(-1.0),&Value::Float(0.5),0).unwrap(),Value::Float(x) if x.is_nan()));}
#[test] fn rejection(){assert_eq!(binary(Op::Pow,&Value::Int(0),&Value::Int(-1),0).unwrap_err(),Error::DeprecatedZeroPower);assert!(matches!(binary(Op::Pow,&Value::Bool(true),&Value::Int(2),0).unwrap(),Value::Int(1)));}
#[test] fn both_routes(){integer(b"<?php return 2**3;",8);integer(b"<?php return 2**3;$a=[];",8);}
