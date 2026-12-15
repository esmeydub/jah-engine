#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Instruction as I},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn check(src:&str,expected:&[u8]){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    assert!(p.instructions().iter().any(|i|matches!(i,I::ElementAlias{..})));
    for mode in MODES {
        let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(1)));assert_eq!(o.as_slice(),expected);
    }
}
#[test]fn active_alias(){check("<?php $a=[10];$r=&$a[0];$b=$a;$b[0]=50;echo $a[0],':',$b[0],':',$r;",b"50:50:50");}
#[test]fn singleton(){check("<?php $a=[10];$r=&$a[0];unset($r);$b=$a;$b[0]=50;echo $a[0],':',$b[0];",b"10:50");}
#[test]fn copy_then_unset(){check("<?php $a=[10];$r=&$a[0];$b=$a;unset($r);$b[0]=20;echo $a[0],':',$b[0];",b"10:20");}
#[test]fn split_then_unset(){check("<?php $a=[10,0];$r=&$a[0];$b=$a;$b[1]=1;unset($r);$b[0]=20;echo $a[0],':',$b[0];",b"20:20");}
#[test]fn scalar_snapshot(){check("<?php $a=[10];$r=&$a[0];$x=$a[0];$r=20;echo $x,':',$a[0];",b"10:20");}
#[test]fn rebind(){check("<?php $a=[10,11];$r=&$a[0];$r=&$a[1];$b=$a;$b[0]=20;$b[1]=30;echo $a[0],':',$b[0],':',$r;",b"10:20:30");}
#[test]fn remove(){check("<?php $a=[10];$r=&$a[0];unset($a[0]);$a[0]=20;echo $r,':',$a[0];",b"10:20");}
#[test]fn bind_missing(){check("<?php $a=[];$r=&$a[0];echo isset($a[0]),':';$r=7;echo $a[0];",b":7");}
#[test]fn shared_plain(){check("<?php $a=[10];$b=$a;$r=&$b[0];$r=20;echo $a[0],':',$b[0];",b"10:20");}
#[test]fn split_distant(){let s=format!("<?php $a=[{}];$r=&$a[0];unset($r);$b=$a;$b[256]=1;$r=&$a[0];$b[0]=20;echo $a[0],':',$b[0],':',$b[256];",vec!["0";257].join(","));check(&s,b"0:20:1");}
#[test]fn assignment_expression(){check("<?php $a=[10];$r=&$a[0];$x=($a[0]=20);$r=30;echo $x,':',$a[0];",b"20:30");}
#[test]fn compile_rejects_unproven_domains(){for s in ["<?php $a=[[1]];$r=&$a[0];","<?php $a=[1];$b=&$a;$r=&$a[0];$b=7;","<?php $a=[1];$r=&$a[0];$r=[2];","<?php $a=[1];$r=&$a[0];if(true){$r=[2];}","<?php $a=[1];$r=&$a[0];return $a;","<?php function f(){$a=[[1]];$r=&$a[0];}","<?php $a=[1];$r=&$a[0];$b=($c=$a);"]{assert!(compile(s.as_bytes(),DEFAULT_LIMITS).is_err(),"{s}");}}
#[test]fn raw_ir_validates_entire_domain_before_execution(){
    let code=[I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ElementAlias{dst:2,array:0,key:1},I::Return{src:1},I::ObjectNew{dst:3}];
    assert_eq!(execution::execute(&code,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);
    let code=[I::ArrayNew{dst:0},I::ElementAlias{dst:0,array:0,key:1},I::Return{src:1}];
    assert_eq!(execution::execute(&code,2,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);
}
#[test]fn pressure_gc_preserves_table_only_reference(){
    for mode in MODES {
        // Keep a registered element alive solely through a table while >4096
        // other reference cells are allocated and released. No raw handles.
        let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::Const{dst:2,value:Value::Int(77)},I::ArraySet{array:0,key:Some(1),src:2},I::ElementAlias{dst:3,array:0,key:1},I::Clear{slot:3},I::ArrayNew{dst:4}];
        for _ in 0..4100 {code.push(I::ElementAlias{dst:3,array:4,key:1});code.push(I::ArrayUnset{array:4,key:1});code.push(I::Clear{slot:3});}
        code.extend([I::ArrayGet{dst:5,array:0,key:1},I::Return{src:5}]);
        let (v,_)=execution::execute_with_array_mode(&code,6,DEFAULT_LIMITS,0,mode).unwrap();
        assert!(matches!(v,Value::Int(77)));
    }
}
