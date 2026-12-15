#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{binary,Op,ArrayMode,Error},Value,DataError};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&str,m:ArrayMode,limit:usize)->Result<(Value,Vec<u8>),Error>{compile(s.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,limit,m)}
fn check(s:&str){for m in MODES{let(v,o)=run(s,m,OUTPUT_LIMIT).unwrap();assert!(matches!(v,Value::Bool(true)),"{s}");assert!(o.is_empty());}}
#[test] fn decimal(){check("<?php return (string)1.5==='1.5' && (string)1.234567890123456==='1.2345678901235' && (string)1.0==='1';");}
#[test] fn exponent(){check("<?php return (string)1e-4==='0.0001' && (string)1e-5==='1.0E-5' && (string)1e13==='10000000000000' && (string)1e14==='1.0E+14';");}
#[test] fn rounding_boundary(){check("<?php return (string)9.99999999999995e13==='1.0E+14' && (string)9.99999999999995e-5==='0.0001';");}
#[test] fn specials(){check("<?php return (string)(-0.0)==='-0' && (string)(1e300*1e300)==='INF' && (string)(-1e300*1e300)==='-INF' && (string)((-1)**0.5)==='NAN';");}
#[test] fn extremes(){check("<?php return (string)(float)'5e-324'==='4.9406564584125E-324' && (string)(float)'1.7976931348623157e308'==='1.7976931348623E+308';");}
#[test] fn echo_both_routes(){for m in MODES{for src in ["<?php echo 1.5,-0.0,1e14;return 1;","<?php $a=[1.5];echo $a[0],-0.0,1e14;return 1;"]{let(v,o)=run(src,m,OUTPUT_LIMIT).unwrap();assert!(matches!(v,Value::Int(1)));assert_eq!(o,b"1.5-01.0E+14");}}}
#[test] fn echo_bound(){for m in MODES{assert_eq!(run("<?php echo 1.5;",m,2).unwrap_err(),Error::Data(DataError::LimitExceeded));assert_eq!(run("<?php $a=[1.5];echo $a[0];",m,2).unwrap_err(),Error::Data(DataError::LimitExceeded));}}
#[test] fn concat_bound(){assert_eq!(binary(Op::Concat,&Value::Float(1.5),&Value::Null,2).unwrap_err(),Error::Data(DataError::LimitExceeded));assert!(matches!(binary(Op::Concat,&Value::Float(1.5),&Value::Null,3).unwrap(),Value::Bytes(x) if x.as_bytes()==b"1.5"));}
#[test] fn alias_cow(){check("<?php $a=[1.5];$b=$a;$b[0].=2.25;$o=new stdClass();$o->x=1.5;$r=&$o->x;$o->x.=2.25;return $a[0]===1.5 && $b[0]==='1.52.25' && $r==='1.52.25';");}
#[test] fn unsupported(){for m in MODES{assert_eq!(run("<?php return (string)[];",m,OUTPUT_LIMIT).unwrap_err(),Error::UnsupportedOperands);assert!(matches!(run("<?php return 1.0=='word';",m,OUTPUT_LIMIT).unwrap().0,Value::Bool(false)));}}
