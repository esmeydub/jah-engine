#![forbid(unsafe_code)]
use php_rust_engine::{ByteString,Value,compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,Op,binary}};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn bytes(s:&[u8])->Value{Value::Bytes(ByteString::from_bytes(s,s.len()).unwrap())}
fn int(op:Op,a:&Value,b:&Value,n:i64){assert!(matches!(binary(op,a,b,64).unwrap(),Value::Int(x) if x==n));}
fn run(s:&[u8],m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
#[test] fn booleans_null(){int(Op::Mod,&Value::Bool(true),&Value::Int(2),1);int(Op::ShiftLeft,&Value::Int(3),&Value::Bool(true),6);int(Op::BitOr,&Value::Null,&Value::Int(7),7);}
#[test] fn decimal_conversion(){for s in [b"02".as_slice(),b"2.0",b"2e0",b" +02 "]{int(Op::BitOr,&bytes(s),&Value::Int(1),3);int(Op::Mod,&Value::Int(7),&bytes(s),1);}}
#[test] fn boundary(){int(Op::Mod,&bytes(b"-9223372036854775808"),&Value::Int(-1),0);int(Op::BitOr,&Value::Float(-9223372036854775808.0),&Value::Int(1),i64::MIN+1);int(Op::BitOr,&Value::Float(9223372036854774784.0),&Value::Int(1),9223372036854774785);}
#[test] fn lossy_or_out_of_range(){for x in [1.5,-1.5,f64::INFINITY,f64::NEG_INFINITY,f64::NAN,9223372036854775808.0,-9223372036854777856.0]{assert_eq!(binary(Op::BitOr,&Value::Float(x),&Value::Int(1),64).unwrap_err(),Error::UnsupportedOperands);}for s in [b"2.5".as_slice(),b"2x",b"1e9999",b"9223372036854775808",b"1\0"]{assert_eq!(binary(Op::Mod,&bytes(s),&Value::Int(3),64).unwrap_err(),Error::UnsupportedOperands);}}
#[test] fn error_domains(){assert_eq!(binary(Op::Mod,&Value::Int(1),&Value::Null,64).unwrap_err(),Error::ModuloByZero);assert_eq!(binary(Op::ShiftRight,&Value::Int(1),&bytes(b"-1"),64).unwrap_err(),Error::NegativeShift);assert_eq!(binary(Op::Mod,&bytes(b"123"),&Value::Int(2),2).unwrap_err(),Error::ResourceLimit);}
#[test] fn large_shifts(){int(Op::ShiftLeft,&bytes(b"1"),&bytes(b"64"),0);int(Op::ShiftRight,&bytes(b"-1"),&Value::Float(64.0),-1);}
#[test] fn string_pair_remains_binary(){assert!(matches!(binary(Op::BitOr,&bytes(b"1"),&bytes(b"2"),64).unwrap(),Value::Bytes(x) if x.as_bytes()==b"3"));int(Op::Mod,&bytes(b"7"),&bytes(b"3"),1);}
#[test] fn complement(){for m in MODES{assert!(matches!(run(b"<?php return ~2.0;",m).unwrap().0,Value::Int(-3)));assert!(matches!(run(b"<?php return ~'2';",m).unwrap().0,Value::Bytes(x) if x.as_bytes()==b"\xcd"));for s in [b"<?php return ~true;".as_slice(),b"<?php return ~null;",b"<?php return ~2.5;"]{assert_eq!(run(s,m).unwrap_err(),Error::UnsupportedOperands);}}}
#[test] fn both_routes_and_alias(){for m in MODES{for s in [b"<?php return 7.0&true;".as_slice(),b"<?php $unused=[];return 7.0&true;"]{assert!(matches!(run(s,m).unwrap().0,Value::Int(1)));}assert!(matches!(run(b"<?php $a='6';$r=&$a;$r%=4.0;return $a;",m).unwrap().0,Value::Int(2)));}}
#[test] fn operand_preserved(){for m in MODES{let(v,o)=run(b"<?php $a='02';$b=$a|1;echo $a;return $b;",m).unwrap();assert!(matches!(v,Value::Int(3)));assert_eq!(o,b"02");}}
