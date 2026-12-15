#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT}, execution::{ArrayMode,Error,Instruction as I,Op,UnaryOp,execute_with_output},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn int(src:&[u8],expected:i64){for mode in MODES{let p=compile(src,DEFAULT_LIMITS).unwrap();let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(x) if x==expected),"{v:?}");assert!(o.is_empty());}}
#[test] fn signs_and_precedence(){int(b"<?php $x=7;return - + -$x+-(2+3)*4;",-13);}
#[test] fn postfix_and_call(){int(b"<?php function f($v){return -$v;} $a=[7];return f(-$a[0]);",7);}
#[test] fn shift_bounds(){int(b"<?php return (1<<63) | (-1>>64);",-1);int(b"<?php return 1<<9223372036854775807;",0);int(b"<?php return -9>>2;",-3);}
#[test] fn chained_and_precedence(){int(b"<?php return (7&3&1)+(1|2^3&6)+(1<<2+1);",10);}
#[test] fn updates_and_alias(){int(b"<?php $a=1;$b=&$a;$b<<=3;$b|=4;$b&=7;$b^=3;$b>>=1;return $a;",3);}
#[test] fn literal_defaults(){int(b"<?php return f();function f($x=+0x10){return $x;}",16);}
#[test] fn lazy_shift(){int(b"<?php return true?7:1<<-1;",7);}
#[test] fn rejection_domains(){for (src,e) in [(b"<?php return 1<<-1;".as_slice(),Error::NegativeShift),(b"<?php return +'word';",Error::UnsupportedOperands),(b"<?php return ~1.5;",Error::UnsupportedOperands),(b"<?php return 1<<2.5;",Error::UnsupportedOperands),(b"<?php return -$missing;",Error::UndefinedSlot)]{for mode in MODES{assert_eq!(compile(src,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),e);}}}
#[test] fn unary_validates_unreachable(){let p=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::Unary{dst:0,op:UnaryOp::Minus,src:1}];assert_eq!(execute_with_output(&p,1,DEFAULT_LIMITS,0).unwrap_err(),Error::InvalidSlot);}
#[test] fn both_routes_and_exact_float_bits(){for general in [false,true]{for (op,input,expected) in [(UnaryOp::Plus,Value::Float(-0.0),(-0.0f64).to_bits()),(UnaryOp::Minus,Value::Float(0.0),(-0.0f64).to_bits()),(UnaryOp::Minus,Value::Float(-0.0),0.0f64.to_bits()),(UnaryOp::Minus,Value::Int(i64::MIN),(9223372036854775808.0f64).to_bits())]{let mut p=vec![I::Const{dst:0,value:input},I::Unary{dst:0,op,src:0},I::Return{src:0}];if general{p.push(I::ObjectNew{dst:0});}let (v,_)=execute_with_output(&p,1,DEFAULT_LIMITS,0).unwrap();assert!(matches!(v,Value::Float(x) if x.to_bits()==expected));}}}
#[test] fn both_routes_integer_edges(){for general in [false,true]{for (op,x,y,expected) in [(Op::ShiftLeft,3,63,i64::MIN),(Op::ShiftRight,-9,2,-3),(Op::ShiftRight,-1,64,-1),(Op::ShiftLeft,1,i64::MAX,0),(Op::BitXor,15,3,12)]{let mut p=vec![I::Const{dst:0,value:Value::Int(x)},I::Const{dst:1,value:Value::Int(y)},I::Binary{dst:0,op,left:0,right:1},I::Return{src:0}];if general{p.push(I::ObjectNew{dst:0});}assert!(matches!(execute_with_output(&p,2,DEFAULT_LIMITS,0).unwrap().0,Value::Int(n) if n==expected));}}}
