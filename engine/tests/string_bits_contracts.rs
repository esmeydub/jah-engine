#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT}, execution::{ArrayMode,Error,Op,binary,execute_with_output,Instruction,UnaryOp},ByteString,DataError,Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn bytes(v:&[u8])->Value {Value::Bytes(ByteString::from_bytes(v,1024).unwrap())}
fn check(v:Value,want:&[u8]) {assert!(matches!(&v,Value::Bytes(x) if x.as_bytes()==want),"{v:?}");}
fn source(src:&[u8],want:&[u8]){for mode in MODES {let p=compile(src,DEFAULT_LIMITS).unwrap();let (v,out)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();check(v,want);assert!(out.is_empty());}}
#[test] fn every_byte_pair(){let a:Vec<u8>=(0..=255).collect();for j in 0..=255u8{let b=vec![j;256];for op in [Op::BitAnd,Op::BitOr,Op::BitXor]{let want:Vec<u8>=a.iter().map(|&x|match op{Op::BitAnd=>x&j,Op::BitOr=>x|j,_=>x^j}).collect();check(binary(op,&bytes(&a),&bytes(&b),256).unwrap(),&want);}}}
#[test] fn complement_all_bytes(){let a:Vec<u8>=(0..=255).collect();let want:Vec<u8>=a.iter().map(|x|!*x).collect();let p=[Instruction::Const{dst:0,value:bytes(&a)},Instruction::Unary{dst:0,op:UnaryOp::BitNot,src:0},Instruction::Return{src:0}];check(execute_with_output(&p,1,DEFAULT_LIMITS,0).unwrap().0,&want);}
#[test] fn lengths_and_order(){for (a,b) in [(b"\xf0\x55".as_slice(),b"\x0f".as_slice()),(b"\x0f".as_slice(),b"\xf0\x55".as_slice())]{check(binary(Op::BitAnd,&bytes(a),&bytes(b),2).unwrap(),b"\0");check(binary(Op::BitOr,&bytes(a),&bytes(b),2).unwrap(),b"\xff\x55");check(binary(Op::BitXor,&bytes(a),&bytes(b),2).unwrap(),b"\xff");}}
#[test] fn limit_and_mixed_operands(){assert_eq!(binary(Op::BitOr,&bytes(b"a"),&bytes(b"bc"),1).unwrap_err(),Error::Data(DataError::LimitExceeded));assert_eq!(binary(Op::BitXor,&bytes(b"a"),&bytes(b"bc"),0).unwrap_err(),Error::Data(DataError::LimitExceeded));assert_eq!(binary(Op::BitAnd,&bytes(b""),&bytes(b"bc"),0).unwrap().kind(),"string");assert!(matches!(binary(Op::BitOr,&bytes(b"1"),&Value::Int(2),8).unwrap(),Value::Int(3)));assert_eq!(binary(Op::BitOr,&bytes(b"x"),&Value::Int(2),8).unwrap_err(),Error::UnsupportedOperands);}
#[test] fn aliases_and_cow(){source(br#"<?php $a="\xf0\x55";$b=$a;$c=&$b;$c|="\x0f";return $a.$b;"#,b"\xf0\x55\xff\x55");}
#[test] fn function_and_property(){source(br#"<?php function f($v){return ~$v;}$o=new stdClass();$o->x="\0\xff";return f($o->x);"#,b"\xff\0");}
#[test] fn binary_numeric_looking_strings(){source(br#"<?php return "1" | "2";"#,b"3");}
#[test] fn chained(){source(br#"<?php return ~~("\xf0\x55" | "\x0f");"#,b"\xff\x55");}
