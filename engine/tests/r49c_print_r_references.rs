#![forbid(unsafe_code)]
//! R49-C: print_r within the verified element-reference ownership domain.
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{ArrayMode, Error, Instruction as I, execute_with_array_mode}, DataError, Value};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn expect(source: &[u8], expected: &[u8]) {
    let program=compile(source,DEFAULT_LIMITS).expect("R49-C verified reference domain");
    for mode in MODES {
        let (_,actual)=program.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert_eq!(actual.as_slice(),expected,"{mode:?}");
    }
}
macro_rules! fixture {
    ($name:ident) => { #[test] fn $name() { expect(include_bytes!(concat!("../fixtures/r49c/",stringify!($name),".php")),include_bytes!(concat!("../fixtures/r49c/",stringify!($name),".expected"))); } };
}
fixture!(active_alias_cow);
fixture!(argument_scalar_snapshot);
fixture!(argument_table_snapshot);
fixture!(argument_reference_update);
fixture!(nested_reference);
fixture!(root_reference_cleanup);
fixture!(call_return);

#[test]
fn reference_output_limit_is_atomic() {
    let program=compile(b"<?php $a=[10];$r=&$a[0];echo 'prefix';print_r($a);",DEFAULT_LIMITS).unwrap();
    let expected=b"prefixArray\n(\n    [0] => 10\n)\n";
    for mode in MODES {
        let (_,out)=program.run_with_array_mode(DEFAULT_LIMITS,expected.len(),mode).unwrap();
        assert_eq!(out.as_slice(),expected);
        let outcome=program.run_capturing_output(DEFAULT_LIMITS,expected.len()-1,mode);
        assert!(matches!(outcome.result,Err(Error::Data(DataError::LimitExceeded))));
        assert_eq!(outcome.output.as_slice(),b"prefix");
    }
}
#[test]
fn closed_domains_still_reject_invalid_cell_writes() {
    for source in [
        b"<?php $a=[1];$r=&$a[0];print_r($a);$r=[2];".as_slice(),
        b"<?php $a=[1];$r=&$a[0];$t=&$a;$t=print_r($a,true);",
        b"<?php $a=[1];$r=&$a[0];print_r($a,$a);",
        b"<?php $a=[1];$a[0]=&$a;print_r($a);",
        b"<?php $a=[[1]];$r=&$a[0][0];$t=&$a;print_r($a);",
    ] { assert!(compile(source,DEFAULT_LIMITS).is_err(),"{}",String::from_utf8_lossy(source)); }
}
fn raw_base() -> Vec<I> {
    vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::Const{dst:2,value:Value::Int(7)},I::ArraySet{array:0,key:Some(1),src:2},I::ElementAlias{dst:3,array:0,key:1},I::Copy{dst:4,src:0}]
}
#[test]
fn raw_snapshot_with_cleanup() {
    let mut code=raw_base();
    code.extend([I::PrintR{dst:5,src:4,return_flag:None},I::Clear{slot:4},I::Return{src:5}]);
    for mode in MODES {
        let (value,out)=execute_with_array_mode(&code,6,DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(value,Value::Bool(true)));
        assert_eq!(out.as_slice(),b"Array\n(\n    [0] => 7\n)\n");
    }
}
#[test]
fn raw_snapshot_rejects_missing_cleanup_and_aliasing() {
    for tail in [
        vec![I::PrintR{dst:5,src:4,return_flag:None},I::Return{src:5}],
        vec![I::PrintR{dst:4,src:4,return_flag:None},I::Clear{slot:4},I::Return{src:2}],
        vec![I::PrintR{dst:5,src:4,return_flag:Some(4)},I::Clear{slot:4},I::Clear{slot:4},I::Return{src:5}],
        vec![I::PrintR{dst:5,src:3,return_flag:None},I::Clear{slot:3},I::Return{src:5}],
        vec![I::PrintR{dst:5,src:4,return_flag:Some(2)},I::Clear{slot:4},I::Return{src:5}],
        vec![I::Return{src:2},I::PrintR{dst:5,src:4,return_flag:None}],
    ] {
        let mut code=raw_base();code.extend(tail);
        for mode in MODES {
            assert!(matches!(execute_with_array_mode(&code,6,DEFAULT_LIMITS,OUTPUT_LIMIT,mode),Err(Error::InvalidProgram)));
        }
    }
}
