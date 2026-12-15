#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{self, ArrayMode, Error, Instruction as I}, Value};
const MODES: [ArrayMode;2] = [ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&[u8],mode:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode)}
#[test] fn ordered_snapshot_mutations(){for mode in MODES{
    let (v,o)=run(b"<?php $a=[10,20,30];foreach($a as $k=>$v){echo $k,':',$v,';';$a[1]=99;unset($a[2]);$a[]=40;}return count($a);",mode).unwrap();
    assert_eq!(o.as_slice(),b"0:10;1:20;2:30;");assert!(matches!(v,Value::Int(5)));
}}
#[test] fn binary_and_mixed_keys(){for mode in MODES{
    let (v,o)=run(b"<?php $a=['\x00\xff'=>5,-2=>6,'01'=>7];foreach($a as $k=>$v){echo $k,':',$v,';';}return $k;",mode).unwrap();
    assert_eq!(o.as_slice(),b"\0\xff:5;-2:6;01:7;");let Value::Bytes(b)=v else{panic!()};assert_eq!(b.as_bytes(),b"01");
}}
#[test] fn empty_and_overlapping_destinations(){for mode in MODES{
    let (v,o)=run(b"<?php $v=9;foreach([] as $v){echo 'bad';}echo $v;foreach([10,20] as $v=>$v){echo $v;}return $v;",mode).unwrap();
    assert_eq!(o.as_slice(),b"901");assert!(matches!(v,Value::Int(1)));
}}
#[test] fn nested_control_and_reentry(){for mode in MODES{
    let (v,o)=run(b"<?php $i=0;$s=0;while($i<3){$i=$i+1;foreach([1,2,3,4] as $v){if($v===2){continue;}if($v===4){break;}$s=$s+$v;}if($i===2){continue;}echo $i;}return $s;",mode).unwrap();
    assert_eq!(o.as_slice(),b"13");assert!(matches!(v,Value::Int(12)));
}}
#[test] fn unset_retains_next_key_and_cow(){for mode in MODES{
    let (v,o)=run(b"<?php $a=[1,2,3];$b=$a;unset($b[2],$b[9],$missing);$b[]=7;unset($a[1]);echo count($a),':',count($b),':',$b[3];return $b[1];",mode).unwrap();
    assert_eq!(o.as_slice(),b"2:3:7");assert!(matches!(v,Value::Int(2)));
    assert_eq!(run(b"<?php $a=1;unset($a);return $a;",mode).unwrap_err(),Error::UndefinedSlot);
}}
#[test] fn source_reassign_during_iteration(){for mode in MODES{
    let (v,o)=run(b"<?php $a=[4,5];foreach($a as $a){echo $a;}return $a;",mode).unwrap();assert_eq!(o.as_slice(),b"45");assert!(matches!(v,Value::Int(5)));
}}
#[test] fn reject_unsupported_iteration(){for s in [b"<?php foreach([1] as &$v){}".as_slice(),b"<?php foreach([1] as $v)",b"<?php break;",b"<?php while(true){break 2;}",b"<?php unset();",b"<?php continue;"]{assert!(compile(s,DEFAULT_LIMITS).is_err());}for mode in MODES{assert_eq!(run(b"<?php foreach(1 as $v){}",mode).unwrap_err(),Error::UnsupportedOperands);}
    for mode in MODES {
        let (_, output) = run(b"<?php foreach([1,2] as $v) break; echo $v;", mode).unwrap();
        assert_eq!(output.as_slice(), b"1");
    }
}
#[test] fn validate_iteration_operands_and_fuel(){
    for invalid in [I::ForeachNext{snapshot:0,cursor:0,key:None,value:1,end:0},I::ForeachNext{snapshot:0,cursor:1,key:Some(0),value:2,end:0}]{let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},invalid];assert_eq!(execution::execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
    let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ForeachNext{snapshot:0,cursor:1,key:None,value:2,end:99}];assert_eq!(execution::execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidTarget);
    let mut l=DEFAULT_LIMITS;l.steps=12;assert_eq!(compile(b"<?php foreach([1,2,3] as $v){echo $v;}",l).unwrap().run(l,OUTPUT_LIMIT).unwrap_err(),Error::StepLimit);
}
