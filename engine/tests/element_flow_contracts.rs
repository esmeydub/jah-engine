#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Instruction as I},Value};
fn check(src:&str,expected:&[u8]){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    assert!(p.instructions().iter().any(|i|matches!(i,I::ElementAlias{..}|I::ElementBind{..}|I::ElementPathAlias{..}|I::ElementPathBind{..})));
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{
        let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(1)));assert_eq!(o.as_slice(),expected);
    }
}
#[test]fn for_increment(){check(r#"<?php $a=[10,20,30];$r=&$a[0];for($i=0;$i<100000;$i++){$r++;}echo $a[0];"#,b"100010");}
#[test]fn while_element(){check(r#"<?php $a=[10];$r=&$a[0];$i=0;while($i<100){$a[0]+=2;$i++;}echo $r;"#,b"210");}
#[test]fn do_loop(){check(r#"<?php $a=[10];$r=&$a[0];$i=0;do{$r++;$i++;}while($i<10);echo $a[0];"#,b"20");}
#[test]fn branch_binding(){check(r#"<?php $a=[1,2];$i=0;if($i){$r=&$a[0];}else{$r=&$a[1];}$r=9;echo $a[0],":",$a[1];"#,b"1:9");}
#[test]fn branch_only(){check(r#"<?php $a=[1];if(true){$r=&$a[0];}echo $a[0];"#,b"1");}
#[test]fn branch_merge_scalar_ref(){check(r#"<?php $a=[1];$r=10;$i=1;if($i){$r=&$a[0];}$r+=3;echo $a[0],":",$r;"#,b"4:4");}
#[test]fn branch_merge_scalar_ref_other(){check(r#"<?php $a=[1];$r=10;$i=0;if($i){$r=&$a[0];}$r+=3;echo $a[0],":",$r;"#,b"1:13");}
#[test]fn active_copy_loop(){check(r#"<?php $a=[1,0];$r=&$a[0];for($i=0;$i<100;$i++){$b=$a;$b[0]=$i;unset($b);}echo $a[0],":",$r;"#,b"99:99");}
#[test]fn singleton_loop(){check(r#"<?php $a=[1];$r=&$a[0];unset($r);$sum=0;for($i=0;$i<100;$i++){$b=$a;$b[0]=2;$sum+=$b[0];unset($b);}echo $a[0],":",$sum;"#,b"1:200");}
#[test]fn bind_unset_loop(){check(r#"<?php $a=[1];for($i=0;$i<4100;$i++){$r=&$a[0];$r=2;unset($a[0],$r);$a[0]=1;}echo $a[0];"#,b"1");}
#[test]fn rebind_loop(){check(r#"<?php $a=[1,2];$r=&$a[0];for($i=0;$i<10;$i++){$r=&$a[1];$r++;$r=&$a[0];$r+=2;}echo $a[0],":",$a[1],":",$r;"#,b"21:12:21");}
#[test]fn continue_break(){check(r#"<?php $a=[0];$r=&$a[0];for($i=0;$i<10;$i++){if($i==2){continue;}if($i==5){break;}$r++;}echo $a[0];"#,b"4");}
#[test]fn nested_loops(){check(r#"<?php $a=[0];$r=&$a[0];for($i=0;$i<3;$i++){for($j=0;$j<4;$j++){if($j==2){continue 2;}$r++;}}echo $a[0];"#,b"6");}
#[test]fn array_recreate(){check(r#"<?php $a=[1];$r=&$a[0];for($i=0;$i<4;$i++){$a=[2];$r=&$a[0];$r++;}echo $a[0],":",$r;"#,b"3:3");}
#[test]fn short_circuit(){check(r#"<?php $a=[1];$r=&$a[0];$x=false && ($r=9);$x=true || ($r=8);$x=($r>0?4:3);echo $a[0],":",$x;"#,b"1:4");}
#[test]fn switch_branch(){check(r#"<?php $a=[1];$r=&$a[0];$i=2;switch($i){case 1:$r=5;break;case 2:$r=6;break;default:$r=7;}echo $a[0];"#,b"6");}
#[test]fn match_branch(){check(r#"<?php $a=[1];$r=&$a[0];$i=2;$x=match($i){1=>($r=5),2=>($r=6),default=>($r=7)};echo $a[0],":",$x;"#,b"6:6");}
#[test]fn reverse_basic(){check(r#"<?php $a=[1];$r=7;$a[0]=&$r;$a[0]=9;echo $r,":",$a[0];"#,b"9:9");}
#[test]fn reverse_existing_ref(){check(r#"<?php $a=[1,2];$r=&$a[0];$a[1]=&$r;$a[1]=8;echo $a[0],":",$a[1],":",$r;"#,b"8:8:8");}
#[test]fn reverse_replacement(){check(r#"<?php $a=[1];$r=&$a[0];$x=7;$a[0]=&$x;$x=9;echo $r,":",$a[0];"#,b"1:9");}
#[test]fn reverse_shared(){check(r#"<?php $a=[1];$b=$a;$r=2;$b[0]=&$r;$r=3;echo $a[0],":",$b[0];"#,b"1:3");}
#[test]fn reverse_shared_active(){check(r#"<?php $a=[1,2];$r=&$a[0];$b=$a;$b[1]=&$r;$r=3;echo $a[0],":",$a[1],":",$b[0],":",$b[1];"#,b"3:2:3:3");}
#[test]fn reverse_missing(){check(r#"<?php $a=[];$a[4]=&$r;echo isset($r),":";$r=5;echo $a[4],":",count($a);"#,b":5:1");}
#[test]fn reverse_loop(){check(r#"<?php $a=[0];$r=1;for($i=0;$i<100;$i++){$a[0]=&$r;$a[0]++;}echo $r,":",$a[0];"#,b"101:101");}
#[test]fn reverse_same_cell(){check(r#"<?php $a=[1];$r=&$a[0];$b=$a;$b[0]=&$r;unset($r);$b[0]=5;echo $a[0],":",$b[0];"#,b"5:5");}
#[test]fn reverse_single_collapse(){check(r#"<?php $a=[1,2];$r=&$a[0];unset($r);$b=$a;$x=3;$b[1]=&$x;$r=&$a[0];$b[0]=9;echo $a[0],":",$b[0],":",$x;"#,b"1:9:3");}
#[test]fn gc_table_only(){check(r#"<?php $a=[77];$r=&$a[0];unset($r);$b=[1];for($i=0;$i<4100;$i++){$r=&$b[0];unset($b[0],$r);$b[0]=1;}echo $a[0];"#,b"77");}
#[test]fn branch_destroy_table(){check(r#"<?php $a=[1];$r=&$a[0];$b=$a;$b[1]=2;unset($r);$i=1;if($i){unset($b);}else{$b=[3];}$c=$a;$c[0]=5;echo $a[0],":",$c[0];"#,b"1:5");}
#[test]fn rejects_join_array_or_ref(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$i=1;if($i){$x=&$r;}else{$x=[2];}$x[0]=3;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_join_undefined_read(){assert!(compile(r#"<?php $a=[1];$i=0;if($i){$r=&$a[0];}echo $r;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_backedge_array_or_scalar(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];for($i=0;$i<2;$i++){$a[0]=2;$a=3;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_backedge_reference_array_write(){assert!(compile(r#"<?php $a=[1];$x=2;for($i=0;$i<2;$i++){$x=[3];$x=&$a[0];}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_reverse_array(){assert!(compile(r#"<?php $a=[1];$r=[2];$a[0]=&$r;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_reverse_self(){assert!(compile(r#"<?php $a=[1];$a[0]=&$a;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn admits_reverse_nested_exact(){check(r#"<?php $a=[[1]];$r=2;$a[0][0]=&$r;"#,b"");}
#[test]fn rejects_reverse_depth_three(){assert!(compile(r#"<?php $a=[[[1]]];$r=2;$a[0][0][0]=&$r;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_reverse_append(){assert!(compile(r#"<?php $a=[1];$r=2;$a[]=&$r;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_reverse_rhs_element(){assert!(compile(r#"<?php $a=[1,2];$a[0]=&$a[1];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_unreachable_object(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];if(false){$o=new stdClass();}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_foreach_now_admitted(){check(r#"<?php $a=[1];$r=&$a[0];foreach($a as $v){echo $v;}"#,b"1");}
#[test]fn rejects_foreach_structural(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $v){unset($a[0]);}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn rejects_uncalled_nested_return(){assert!(compile(r#"<?php function f(){return [[1]];}$a=[1];$r=&$a[0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn raw_ir_backedge_is_rechecked(){
    let code=[I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ElementAlias{dst:2,array:0,key:1},I::Const{dst:0,value:Value::Int(1)},I::Jump{target:2}];
    assert_eq!(execution::execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);
}
#[test]fn raw_ir_cfg_state_budget(){
    let mut code=vec![I::Jump{target:1},I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ElementAlias{dst:2,array:0,key:1}];
    for _ in 0..2050{code.push(I::Clear{slot:3});}
    code.push(I::Return{src:1});
    assert_eq!(execution::execute(&code,4096,DEFAULT_LIMITS).unwrap_err(),Error::ResourceLimit);
}
#[test]fn raw_ir_fuel_still_enforced(){
    let code=[I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ElementAlias{dst:2,array:0,key:1},I::Jump{target:3}];
    let mut limits=DEFAULT_LIMITS;limits.steps=12;
    assert_eq!(execution::execute(&code,3,limits).unwrap_err(),Error::StepLimit);
}
