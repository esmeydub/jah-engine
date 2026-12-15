#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},HeapError,Value};
const EXACT:&str=include_str!("../fixtures/c01_r4/local_single-65536.php");
fn source(n:usize)->String{EXACT.replace("<65536;",&format!("<{n};"))}
fn check(src:&str,wanted:&[u8],mode:ArrayMode){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    let (value,out)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
    assert!(matches!(value,Value::Int(1)));assert_eq!(out.as_slice(),wanted);
}
#[test]fn exact_incident_both_modes(){
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{check(EXACT,b"65535:9",mode);}
}
#[test]fn original_sizes_and_predicted_r3_frontier(){
    for n in [4096usize,16384,65026,65027,65028]{
        let src=source(n);let want=format!("{}:9",n-1);
        for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{check(&src,want.as_bytes(),mode);}
    }
}
#[test]fn accumulated_budget_is_not_reset_by_return(){
    let src=source(90000);check(&src,b"89999:9",ArrayMode::Contiguous);
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    assert!(matches!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Segmented),
        Err(Error::ResourceLimit|Error::Heap(HeapError::WorkLimit))));
}
#[test]fn recursive_return_and_collapse(){
    let src=r#"<?php function f($x,$n){if($n===0){$a=[$x];$r=&$a[0];return $a;}return f($x,$n-1);}$a=[0];$b=[0];for($i=0;$i<4096;$i++){$a=f($i,2);$b=$a;$b[0]=9;}echo $a[0],":",$b[0];"#;
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{check(src,b"4095:9",mode);}
}
