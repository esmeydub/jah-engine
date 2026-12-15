#![forbid(unsafe_code)]
use php_rust_engine::{ByteString,Value,compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,Op,binary}};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn bytes(s:&[u8])->Value{Value::Bytes(ByteString::from_bytes(s,s.len()).unwrap())}
fn run(s:&[u8],m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
#[test] fn numeric(){for m in MODES{assert!(matches!(run(b"<?php $a='002';$a++;return $a;",m).unwrap().0,Value::Int(3)));assert!(matches!(run(b"<?php $a='2e0';--$a;return $a;",m).unwrap().0,Value::Float(x) if x==1.0));}}
#[test] fn boundaries(){assert!(matches!(binary(Op::IncrementNumeric,&bytes(b"9223372036854775807"),&Value::Int(1),64).unwrap(),Value::Float(x) if x==9223372036854775808.0));assert!(matches!(binary(Op::DecrementNumeric,&bytes(b"-9223372036854775808"),&Value::Int(1),64).unwrap(),Value::Float(x) if x==-9223372036854775808.0));}
#[test] fn carry(){for (a,b) in [(b"z9".as_slice(),b"aa0".as_slice()),(b"9Z",b"10A"),(b"a9z",b"b0a"),(b"Z9",b"AA0"),(b"2x",b"2y")]{assert!(matches!(binary(Op::IncrementNumeric,&bytes(a),&Value::Int(1),64).unwrap(),Value::Bytes(x) if x.as_bytes()==b));}}
#[test] fn null_routes(){for m in MODES{for s in [b"<?php $a=null;$a++;return $a;".as_slice(),b"<?php $unused=[];$a=null;++$a;return $a;"]{assert!(matches!(run(s,m).unwrap().0,Value::Int(1)));}}}
#[test] fn warnings_rejected(){for m in MODES{for s in [b"<?php $a=true;$a++;".as_slice(),b"<?php $a=null;$a--;",b"<?php $a='';$a++;",b"<?php $a='foo!';$a++;",b"<?php $a='abc';$a--;" ]{assert_eq!(run(s,m).unwrap_err(),Error::UnsupportedOperands);}}}
#[test] fn limit_and_growth(){assert_eq!(binary(Op::IncrementNumeric,&bytes(b"ZZ"),&Value::Int(1),2).unwrap_err(),Error::ResourceLimit);assert_eq!(binary(Op::IncrementNumeric,&bytes(b"123"),&Value::Int(1),2).unwrap_err(),Error::ResourceLimit);assert!(matches!(binary(Op::IncrementNumeric,&bytes(b"ZZ"),&Value::Int(1),3).unwrap(),Value::Bytes(s) if s.as_bytes()==b"AAA"));}
#[test] fn copy_and_alias(){for m in MODES{let(v,o)=run(b"<?php $a='Z9';$b=$a;$r=&$a;$r++;echo $b;return $a;",m).unwrap();assert!(matches!(v,Value::Bytes(s) if s.as_bytes()==b"AA0"));assert_eq!(o,b"Z9");}}
#[test] fn cumulative_across_calls(){let src=format!("<?php function f($a){{$a++;}}$s='{}';for($i=0;$i<2048;$i++){{f($s);}}", "a".repeat(32768));for m in MODES{assert_eq!(run(src.as_bytes(),m).unwrap_err(),Error::ResourceLimit);}}
#[test] fn expression_scope(){for s in [b"<?php $a=1;return ++$a++;".as_slice(),b"<?php $a=[1];$a[]++;"]{assert!(compile(s,DEFAULT_LIMITS).is_err());}}
