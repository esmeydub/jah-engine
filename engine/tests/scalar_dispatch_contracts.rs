#![forbid(unsafe_code)]
use php_rust_engine::{ByteString, Value, DataError};
use php_rust_engine::execution::{execute_with_output, Instruction as I, Limits, Op, Error};
fn limits()->Limits { Limits { slots:8, instructions:64, steps:256, string_bytes:32 } }
fn c(dst:usize,value:Value)->I {I::Const{dst,value}}
fn b(dst:usize,op:Op,left:usize,right:usize)->I {I::Binary{dst,op,left,right}}
fn bytes(s:&[u8])->Value {Value::Bytes(ByteString::from_bytes(s,32).unwrap())}
fn observe(r:Result<(Value,Vec<u8>),Error>)->Result<(String,Vec<u8>),Error>{
    r.map(|(v,o)| (match v {Value::Float(x) if x.is_nan()=>String::from("NaN"),Value::Float(x)=>format!("float:{:016x}",x.to_bits()),v=>format!("{v:?}")},o))
}
// An unreachable but valid ObjectNew excludes the scalar route.
fn compare(mut p:Vec<I>,n:usize,l:Limits,out:usize)->Result<(String,Vec<u8>),Error>{
    let fast=observe(execute_with_output(&p,n,l,out));
    p.push(I::ObjectNew{dst:0});
    let general=observe(execute_with_output(&p,n,l,out));
    assert_eq!(fast,general);
    fast
}
#[test] fn loop_and_in_place(){
    let p=vec![c(0,Value::Int(0)),c(1,Value::Int(1)),c(2,Value::Int(10)),b(0,Op::Add,0,1),b(3,Op::Less,0,2),I::JumpIfFalse{src:3,target:7},I::Jump{target:3},I::Copy{dst:4,src:0},I::Emit{src:4},I::Return{src:4}];
    assert_eq!(compare(p,5,limits(),32).unwrap().1,b"10");
}
#[test] fn integer_ops_and_boundaries(){
    use Op::*;
    for op in [Add,Sub,Mul,Div,Mod,StrictEq,StrictNe,Less,LessEq,Greater,GreaterEq,Concat] {
        for (x,y) in [(0,0),(7,3),(-7,3),(i64::MIN,-1),(i64::MAX,1),(i64::MAX,2)] {
            let p=vec![c(0,Value::Int(x)),c(1,Value::Int(y)),b(0,op,0,1),I::Return{src:0}];
            let _=compare(p,2,limits(),0);
        }
    }
}
#[test] fn mixed_values_and_float_bits(){
    use Op::*;
    for op in [Add,Sub,Mul,Div,Mod,StrictEq,StrictNe,Less,LessEq,Greater,GreaterEq,Concat] {
        for (x,y) in [(Value::Float(-0.0),Value::Int(1)),(Value::Float(f64::NAN),Value::Float(1.0)),(Value::Int(1),Value::Float(0.0)),(Value::Bool(true),Value::Null),(bytes(b"\0\xff"),bytes(b"A"))] {
            let p=vec![c(0,x),c(1,y),b(2,op,0,1),I::Return{src:2}];
            let _=compare(p,3,limits(),0);
        }
    }
}
#[test] fn buffered_binary_and_integer_output(){
    let p=vec![c(0,bytes(b"\0\xff")),c(1,Value::Int(i64::MIN)),c(2,Value::Bool(true)),c(3,Value::Null),c(4,Value::Bool(false)),I::Emit{src:0},I::Emit{src:1},I::Emit{src:2},I::Emit{src:3},I::Emit{src:4},I::Return{src:0}];
    assert_eq!(compare(p,5,limits(),32).unwrap().1,b"\0\xff-92233720368547758081");
}
#[test] fn clear_and_undefined(){
    let p=vec![c(0,Value::Int(9)),I::Clear{slot:0},I::Return{src:0}];
    assert_eq!(compare(p,1,limits(),0),Err(Error::UndefinedSlot));
}
#[test] fn exact_fuel_and_branch(){
    for steps in 0..8 {
        let mut l=limits();l.steps=steps;
        let p=vec![c(0,bytes(b"0")),I::Truth{dst:1,src:0,negate:false},I::JumpIfFalse{src:1,target:4},I::Emit{src:0},I::Return{src:1}];
        let r=compare(p,2,l,0);if steps<4{assert_eq!(r,Err(Error::StepLimit));}else{assert_eq!(r.unwrap().1,b"");}
    }
}
#[test] fn output_and_concat_limits(){
    let p=vec![c(0,bytes(b"abcd")),I::Emit{src:0},I::Return{src:0}];
    assert_eq!(compare(p,1,limits(),3),Err(Error::Data(DataError::LimitExceeded)));
    let mut l=limits();l.string_bytes=4;
    let p=vec![c(0,bytes(b"abcd")),c(1,bytes(b"x")),b(2,Op::Concat,0,1),I::Return{src:2}];
    assert_eq!(compare(p,3,l,0),Err(Error::Data(DataError::LimitExceeded)));
}
#[test] fn general_route_preserves_aliases(){
    let p=[c(0,Value::Int(1)),I::BindAlias{dst:1,src:0},c(1,Value::Int(9)),I::Return{src:0}];
    assert!(matches!(execute_with_output(&p,2,limits(),0).unwrap().0,Value::Int(9)));
}
#[test] fn numeric_fuel_exact_and_in_place() {
    for steps in 0..18 {
        let mut l=limits(); l.steps=steps;
        let p=vec![c(0,Value::Int(0)),c(1,Value::Int(1)),c(2,Value::Int(3)),b(0,Op::Add,0,1),b(3,Op::Less,0,2),I::JumpIfFalse{src:3,target:7},I::Jump{target:3},I::Return{src:0}];
        let r=compare(p,4,l,0);
        if steps<15 { assert_eq!(r,Err(Error::StepLimit)); }
        else { assert_eq!(r.unwrap().0,"Int(3)"); }
    }
}
#[test] fn numeric_overflow_then_floating_comparison() {
    let p=vec![c(0,Value::Int(i64::MAX)),c(1,Value::Int(1)),b(0,Op::Add,0,1),c(2,Value::Float(0.0)),b(3,Op::Less,2,0),I::Return{src:3}];
    assert_eq!(compare(p,4,limits(),0).unwrap().0,"Bool(true)");
}
#[test] fn numeric_output_and_undefined() {
    let p=vec![c(0,Value::Int(-15)),I::Emit{src:0},I::Return{src:0}];
    assert_eq!(compare(p,1,limits(),2),Err(Error::Data(DataError::LimitExceeded)));
    let p=vec![c(0,Value::Int(7)),I::Clear{slot:0},b(0,Op::Add,0,0),I::Return{src:0}];
    assert_eq!(compare(p,1,limits(),0),Err(Error::UndefinedSlot));
}
#[test] fn generated_numeric_loops_match_general() {
    for n in 1..32i64 {
        let p=vec![c(0,Value::Int(0)),c(1,Value::Int(0)),c(2,Value::Int(n)),c(3,Value::Int(1)),b(4,Op::Less,0,2),I::JumpIfFalse{src:4,target:9},b(1,Op::Add,1,0),b(0,Op::Add,0,3),I::Jump{target:4},I::Return{src:1}];
        let r=compare(p,5,limits(),0).unwrap();
        assert_eq!(r.0,format!("Int({})",n*(n-1)/2));
    }
}
