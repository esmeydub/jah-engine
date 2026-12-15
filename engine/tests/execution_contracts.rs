use php_rust_engine::{Value, ByteString, DataError, PhpArray};
use php_rust_engine::execution::{binary, execute, Instruction as I, Op, Limits, Error};
fn l() -> Limits { Limits { slots: 8, instructions: 32, steps: 128, string_bytes: 8 } }
fn c(dst:usize,value:Value)->I { I::Const{dst,value} }
fn b(dst:usize,op:Op,left:usize,right:usize)->I { I::Binary{dst,op,left,right} }
fn err(p:&[I],n:usize,limits:Limits,e:Error) { assert_eq!(execute(p,n,limits).unwrap_err(),e); }
#[test] fn overflow_promotes_and_remainder_is_safe() {
    assert!(matches!(binary(Op::Add,&Value::Int(i64::MAX),&Value::Int(1),8).unwrap(),Value::Float(x) if x == 9223372036854775808.0));
    assert!(matches!(binary(Op::Mod,&Value::Int(i64::MIN),&Value::Int(-1),8).unwrap(),Value::Int(0)));
    assert!(matches!(binary(Op::Div,&Value::Int(i64::MIN),&Value::Int(-1),8).unwrap(),Value::Float(x) if x == 9223372036854775808.0));
}
#[test] fn exact_division_and_zero() {
    assert!(matches!(binary(Op::Div,&Value::Int(6),&Value::Int(3),8).unwrap(),Value::Int(2)));
    assert!(matches!(binary(Op::Div,&Value::Float(6.0),&Value::Int(3),8).unwrap(),Value::Float(x) if x==2.0));
    assert_eq!(binary(Op::Div,&Value::Int(1),&Value::Float(-0.0),8).unwrap_err(),Error::DivisionByZero);
    assert_eq!(binary(Op::Mod,&Value::Int(1),&Value::Int(0),8).unwrap_err(),Error::ModuloByZero);
}
#[test] fn strict_scalar_identity_and_unsupported_coercion() {
    assert!(matches!(binary(Op::StrictEq,&Value::Int(1),&Value::Float(1.0),8).unwrap(),Value::Bool(false)));
    assert!(matches!(binary(Op::StrictEq,&Value::Float(f64::NAN),&Value::Float(f64::NAN),8).unwrap(),Value::Bool(false)));
    assert!(matches!(binary(Op::Add,&Value::Bool(true),&Value::Int(1),8).unwrap(),Value::Int(2)));
    assert!(matches!(binary(Op::Mod,&Value::Float(4.0),&Value::Int(2),8).unwrap(),Value::Int(0)));assert_eq!(binary(Op::Mod,&Value::Float(4.5),&Value::Int(2),8).unwrap_err(),Error::UnsupportedOperands);
}
#[test] fn binary_concat_limits_and_source_ownership() {
    let a=ByteString::from_bytes(b"\0\xff",8).unwrap(); let z=ByteString::from_bytes(b"x",8).unwrap();
    let (a,z)=(Value::Bytes(a),Value::Bytes(z));
    assert_eq!(binary(Op::Concat,&a,&z,2).unwrap_err(),Error::Data(DataError::LimitExceeded));
    assert!(matches!(binary(Op::Concat,&a,&z,3).unwrap(),Value::Bytes(x) if x.as_bytes()==b"\0\xffx"));
    assert!(matches!(a,Value::Bytes(x) if x.as_bytes()==b"\0\xff"));
}
#[test] fn validate_unreachable_and_limits_before_execution() {
    err(&[c(0,Value::Int(1)),I::Return{src:0},I::Jump{target:10}],1,l(),Error::InvalidTarget);
    err(&[I::Return{src:8}],1,l(),Error::InvalidSlot);
    err(&[I::Return{src:0}],9,l(),Error::ResourceLimit);
    err(&[],1,l(),Error::InvalidProgram);
    err(&[c(0,Value::Bytes(ByteString::from_bytes(b"123456789",9).unwrap())),I::Return{src:0}],1,l(),Error::ResourceLimit);
    err(&[c(0,Value::Array(PhpArray::new(1))),I::Return{src:0}],1,l(),Error::UnsupportedValue);
}
#[test] fn undefined_and_fuel_and_fallthrough() {
    err(&[I::Return{src:0}],1,l(),Error::UndefinedSlot);
    err(&[I::Jump{target:0}],1,l(),Error::StepLimit);
    err(&[c(0,Value::Int(0))],1,l(),Error::MissingReturn);
    let mut limited=l(); limited.steps=1;
    err(&[c(0,Value::Int(1)),I::Return{src:0}],1,limited,Error::StepLimit);
    limited.steps=2;
    assert!(matches!(execute(&[c(0,Value::Int(1)),I::Return{src:0}],1,limited).unwrap(),Value::Int(1)));
}
#[test] fn in_place_ops_copy_and_loop() {
    let p=[c(0,Value::Int(0)),c(1,Value::Int(1)),c(2,Value::Int(10)),b(0,Op::Add,0,1),b(3,Op::Less,0,2),I::JumpIfFalse{src:3,target:7},I::Jump{target:3},I::Copy{dst:4,src:0},I::Return{src:4}];
    assert!(matches!(execute(&p,5,l()).unwrap(),Value::Int(10)));
}
#[test] fn truthiness_binary_zero_and_nonzero() {
    for (s, expected) in [(b"0".as_slice(),1),(b"".as_slice(),1),(b"00".as_slice(),2),(b"\0".as_slice(),2)] {
        let p=[c(0,Value::Bytes(ByteString::from_bytes(s,8).unwrap())),c(1,Value::Int(1)),I::JumpIfFalse{src:0,target:4},c(1,Value::Int(2)),I::Return{src:1}];
        assert!(matches!(execute(&p,2,l()).unwrap(),Value::Int(x) if x==expected));
    }
}
