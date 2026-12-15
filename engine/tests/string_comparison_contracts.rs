#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT}, execution::{ArrayMode,Error,Op,binary},ByteString,Value};
fn bytes(v:&[u8])->Value { Value::Bytes(ByteString::from_bytes(v,DEFAULT_LIMITS.string_bytes).unwrap()) }
fn cmp(a:&Value,b:&Value,want:i64) {
    assert!(matches!(binary(Op::Spaceship,a,b,DEFAULT_LIMITS.string_bytes).unwrap(),Value::Int(v) if v==want),"{a:?} {b:?} expected {want}");
    for (op, expected) in [(Op::LooseEq,want==0),(Op::LooseNe,want!=0),(Op::Less,want<0),(Op::LessEq,want<=0),(Op::Greater,want>0),(Op::GreaterEq,want>=0)] {
        assert!(matches!(binary(op,a,b,DEFAULT_LIMITS.string_bytes).unwrap(),Value::Bool(v) if v==expected));
    }
}
fn pair(a:&[u8],b:&[u8],want:i64) {cmp(&bytes(a),&bytes(b),want);cmp(&bytes(b),&bytes(a),-want);}
#[test] fn binary_order(){pair(b"a\0z",b"a\0a",1);pair(b"\xff",b"\x80",1);pair(b"",b"\0",-1);pair(b"01x",b"1",-1);pair(b"1\0",b"1",1);pair(b"0x10",b"16",-1);}
#[test] fn numeric_order(){pair(b"  +02\r\n",b"2.0",0);pair(b"2",b"10",-1);pair(b".5",b"5e-1",0);pair(b"5.",b"5",0);pair(b"0e9999",b"-0.0",0);pair(b"1e-9999",b"0",0);pair(b"1e+",b"1",1);pair(b"1_0",b"10",1);pair(b"\x0b2\x0c",b"2",0);}
#[test] fn integer_precision(){pair(b"9007199254740993",b"9007199254740992",1);pair(b"9223372036854775807",b"9223372036854775808",-1);pair(b"9223372036854775808",b"9223372036854775809",-1);pair(b"-9223372036854775809",b"-9223372036854775810",-1);pair(b"-9223372036854775808 ",b"-9223372036854775808",-1);pair(b"10000000000000000000e-20",b"1",1);}
#[test] fn infinity_fallback(){pair(b"1e9999",b"2e9999",-1);pair(b"-1e9999",b"-2e9999",-1);pair(b"1e9999",b"0",1);pair(b"1e9999",b"1e9999",0);}
#[test] fn null_and_bool(){cmp(&Value::Null,&bytes(b"0"),-1);cmp(&bytes(b""),&Value::Null,0);cmp(&Value::Bool(false),&bytes(b"0"),0);cmp(&Value::Bool(true),&bytes(b"00"),0);cmp(&Value::Bool(false),&bytes(b"\0"),-1);}
#[test] fn number_string(){cmp(&Value::Int(10),&bytes(b"2x"),-1);cmp(&Value::Int(i64::MIN),&bytes(b"-9223372036854775808x"),-1);cmp(&Value::Int(i64::MAX),&bytes(b"9223372036854775808"),0);cmp(&Value::Float(0.5),&bytes(b".5"),0);cmp(&bytes(b"2e9999"),&Value::Float(f64::INFINITY),0);}
#[test] fn unordered(){let n=Value::Float(f64::NAN);let s=bytes(b"1");for(a,b) in [(&n,&s),(&s,&n)]{assert!(matches!(binary(Op::Spaceship,a,b,1).unwrap(),Value::Int(1)));for op in [Op::LooseEq,Op::Less,Op::LessEq,Op::Greater,Op::GreaterEq]{assert!(matches!(binary(op,a,b,1).unwrap(),Value::Bool(false)));}assert!(matches!(binary(Op::LooseNe,a,b,1).unwrap(),Value::Bool(true)));}}
#[test] fn limits_and_unsupported(){let x=bytes(b"123");assert_eq!(binary(Op::LooseEq,&x,&Value::Int(123),2).unwrap_err(),Error::ResourceLimit);assert!(matches!(binary(Op::LooseEq,&bytes(b"word"),&Value::Float(1.0),4).unwrap(),Value::Bool(false)));assert!(matches!(binary(Op::Add,&x,&Value::Int(1),4).unwrap(),Value::Int(124)));}
#[test] fn large_zero_prefix(){let mut v=vec![b'0';65536];v.push(b'2');pair(&v,b"2",0);}
#[test] fn native_source(){for src in [br#"<?php $a="01";$b=$a;$r=&$b;$r="1.0";return $a==$b && $a!==$b;"#.as_slice(),br#"<?php function f($v){return $v==2;} $o=new stdClass();$o->x="02";return f($o->x);"#,br#"<?php $a=[" 2 "];return $a[0]==2.0;"#,br#"<?php return false=="0" && null!="0";"#]{for m in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,o)=compile(src,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap();assert!(matches!(v,Value::Bool(true)));assert!(o.is_empty());}}}
