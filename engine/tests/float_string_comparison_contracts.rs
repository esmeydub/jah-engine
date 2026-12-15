#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{binary,Op,ArrayMode,Error},ByteString,Value};
fn text(s:&[u8])->Value{Value::Bytes(ByteString::from_bytes(s,DEFAULT_LIMITS.string_bytes).unwrap())}
fn cmp(a:&Value,b:&Value,n:i64){
    assert!(matches!(binary(Op::Spaceship,a,b,DEFAULT_LIMITS.string_bytes).unwrap(),Value::Int(v) if v==n));
    for (op,w) in [(Op::LooseEq,n==0),(Op::LooseNe,n!=0),(Op::Less,n<0),(Op::LessEq,n<=0),(Op::Greater,n>0),(Op::GreaterEq,n>=0)]{assert!(matches!(binary(op,a,b,DEFAULT_LIMITS.string_bytes).unwrap(),Value::Bool(v) if v==w));}
}
fn pair(a:f64,b:&[u8],n:i64){let (x,y)=(Value::Float(a),text(b));cmp(&x,&y,n);cmp(&y,&x,-n);}
fn check(s:&str){for m in [ArrayMode::Contiguous,ArrayMode::Segmented]{let(v,o)=compile(s.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{s}");assert!(o.is_empty());}}
#[test] fn binary_lexical(){pair(1.5,b"1.5x",-1);pair(1.5,b"",1);pair(-0.0,b"-0x",-1);pair(1.0,b"\xff",-1);pair(1.0,b"1\0",-1);}
#[test] fn numeric_precedence(){pair(1.5,b" 1.50 ",0);pair(-0.0,b"0",0);pair(1e14,b"100000000000000",0);pair(1.0,b"1e+",-1);}
#[test] fn special_values(){pair(f64::INFINITY,b"INF",0);pair(f64::NEG_INFINITY,b"-INF",0);pair(f64::INFINITY,b"1e9999",0);pair(f64::NEG_INFINITY,b"1e9999",-1);}
#[test] fn unordered_nan(){let n=Value::Float(f64::NAN);for s in [b"NAN".as_slice(),b"1",b"",b"\xff"]{let x=text(s);for(a,b) in [(&n,&x),(&x,&n)]{assert!(matches!(binary(Op::Spaceship,a,b,1024).unwrap(),Value::Int(1)));assert!(matches!(binary(Op::LooseNe,a,b,1024).unwrap(),Value::Bool(true)));for op in [Op::LooseEq,Op::Less,Op::LessEq,Op::Greater,Op::GreaterEq]{assert!(matches!(binary(op,a,b,1024).unwrap(),Value::Bool(false)));}}}}
#[test] fn precision_and_extremes(){pair(1.234567890123456,b"1.2345678901235x",-1);pair(1e14,b"1.0E+14x",-1);pair(f64::from_bits(1),b"4.9406564584125E-324x",-1);}
#[test] fn string_limit(){let x=text(b"word");assert_eq!(binary(Op::LooseEq,&Value::Float(1.0),&x,3).unwrap_err(),Error::ResourceLimit);assert_eq!(binary(Op::LooseEq,&Value::Float(f64::NAN),&x,3).unwrap_err(),Error::ResourceLimit);pair(1.0,b"word",-1);}
#[test] fn compounds(){check("<?php return [1.5]<['1.5x'] && [2**1024]==['INF'] && [(-1)**0.5]!=['NAN'];");check("<?php $a=new stdClass();$b=new stdClass();$a->x=2**1024;$b->x='INF';return $a==$b && $a!==$b;");}
#[test] fn alias_and_lazy(){check("<?php $a=1.5;$r=&$a;$old=$a<'1.5x';$r=2.0;return $old && $a>'1.5x' && !(false && ((1/0)<'x'));");}
