#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Instruction as I},Value};
fn positive(src:&str,want:&[u8]){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{
        let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(1)));assert_eq!(o.as_slice(),want);
    }
}
#[test]fn direct(){positive(r#"<?php $a=[[10]];$r=&$a[0][0];$r=20;echo $a[0][0],":",$r;"#,b"20:20");}
#[test]fn active_copy(){positive(r#"<?php $a=[[10]];$r=&$a[0][0];$b=$a;$b[0][0]=20;echo $a[0][0],":",$r;"#,b"20:20");}
#[test]fn singleton_copy(){positive(r#"<?php $a=[[10]];$r=&$a[0][0];unset($r);$b=$a;$b[0][0]=20;echo $a[0][0],":",$b[0][0];"#,b"10:20");}
#[test]fn copy_before_unset(){positive(r#"<?php $a=[[10]];$r=&$a[0][0];$b=$a;unset($r);$b[0][0]=20;echo $a[0][0],":",$b[0][0];"#,b"10:20");}
#[test]fn split_before_unset(){positive(r#"<?php $a=[[1,2]];$r=&$a[0][0];$b=$a;$b[0][1]=8;unset($r);$a[0][0]=9;echo $b[0][0],":",$a[0][1],":",$b[0][1];"#,b"9:2:8");}
#[test]fn reverse_bind(){positive(r#"<?php $a=[[1]];$r=2;$a[0][0]=&$r;$r=8;echo $a[0][0],":",$r;"#,b"8:8");}
#[test]fn rebind_element(){positive(r#"<?php $a=[[1,2]];$r=&$a[0][0];$r=&$a[0][1];$b=$a;$b[0][0]=8;$b[0][1]=9;echo $a[0][0],":",$a[0][1],":",$r;"#,b"1:9:9");}
#[test]fn rebind_variable(){positive(r#"<?php $a=[[1]];$r=&$a[0][0];$x=4;$r=&$x;$b=$a;$b[0][0]=8;echo $a[0][0],":",$b[0][0],":",$r;"#,b"1:8:4");}
#[test]fn unset_keeps_alias(){positive(r#"<?php $a=[[1,2]];$r=&$a[0][0];unset($a[0][0]);$a[0][]=9;$a[0][0]=7;echo $r,":",$a[0][0],":",$a[0][2];"#,b"1:7:9");}
#[test]fn binary_mixed(){positive(r#"<?php $a=["p\0\xff"=>["k\0b"=>10]];$r=&$a["p\0\xff"]["k\0b"];$b=$a;$b["p\0\xff"]["k\0b"]=20;echo $r,":",$a["p\0\xff"]["k\0b"];"#,b"20:20");}
#[test]fn two_child_owners(){positive(r#"<?php $c=[1];$a=[$c,$c];$r=&$a[0][0];$r=9;echo $c[0],":",$a[0][0],":",$a[1][0];"#,b"1:9:1");}
#[test]fn parent_copy_then_bind(){positive(r#"<?php $a=[[1],[2]];$b=$a;$r=&$b[0][0];$r=8;echo $a[0][0],":",$b[0][0],":",$b[1][0];"#,b"1:8:2");}
#[test]fn distant_shared_block(){positive(r#"<?php $c=[];for($i=0;$i<257;$i++){$c[]=$i;}$a=[$c];unset($c);$r=&$a[0][0];$b=$a;$b[0][256]=99;unset($r);$b[0][0]=77;echo $a[0][0],":",$a[0][256],":",$b[0][256];"#,b"77:256:99");}
#[test]fn key_snapshots(){positive(r#"<?php $a=[[1]];$i=0;$j=0;$r=&$a[$i++][$j++];echo $i,":",$j,":",$r;"#,b"1:1:1");}
#[test]fn quiet_terminal(){positive(r#"<?php $a=[[]];$r=&$a[0][4];echo isset($a[0][4]),":",empty($a[0][4]),":";$r=7;echo isset($a[0][4]),":",$a[0][4];"#,b":1:1:7");}
#[test]fn byref_scalar_param(){positive(r#"<?php function f(&$x){$x++;return $x;}$a=[[1]];echo f($a[0][0]),":",$a[0][0];"#,b"2:2");}
#[test]fn byvalue_parent_return(){positive(r#"<?php function f($a){$r=&$a[0][0];$r=8;return $a;}$a=[[1]];$b=f($a);echo $a[0][0],":",$b[0][0];"#,b"1:8");}
#[test]fn local_parent_return(){positive(r#"<?php function f(){$a=[[1]];$r=&$a[0][0];return $a;}$a=f();$b=$a;$b[0][0]=9;echo $a[0][0],":",$b[0][0];"#,b"1:9");}
#[test]fn recursive_parent(){positive(r#"<?php function f($a,$n){if($n==0){$r=&$a[0][0];$r=8;return $a;}$b=f($a,$n-1);return $b;}$a=[[1]];$b=f($a,2);echo $a[0][0],":",$b[0][0];"#,b"1:8");}
#[test]fn branch(){positive(r#"<?php $a=[[1,2]];$i=0;if($i){$r=&$a[0][0];}else{$r=&$a[0][1];}$r=9;echo $a[0][0],":",$a[0][1];"#,b"1:9");}
#[test]fn loop_compound(){positive(r#"<?php $a=[[1]];$r=&$a[0][0];for($i=0;$i<100;$i++){$a[0][0]+=2;}$a[0][0]++;echo $r;"#,b"202");}
#[test]fn gc_reachable_child(){positive(r#"<?php function churn($x){$y=&$x;return $x;}$a=[[77]];$r=&$a[0][0];unset($r);for($i=0;$i<4200;$i++){churn($i);}echo $a[0][0];"#,b"77");}
#[test]fn root_release(){positive(r#"<?php $a=[[1,2]];$r=&$a[0][0];$b=$a;$b[0][1]=3;unset($r,$b);$c=$a;$c[0][0]=9;echo $a[0][0],":",$c[0][0];"#,b"1:9");}
#[test]fn mixed_parent_promotion(){positive(r#"<?php $a=[ [1], "x"=>[2] ];$r=&$a["x"][0];$b=$a;$b[0][0]=7;$r=8;echo $a[0][0],":",$b[0][0],":",$b["x"][0];"#,b"1:7:8");}
#[test]fn assignment_result(){positive(r#"<?php $a=[[1]];$r=&$a[0][0];$x=($a[0][0]=7);$r=8;echo $x,":",$a[0][0];"#,b"7:8");}
#[test]fn reverse_replacement(){positive(r#"<?php $a=[[1]];$r=&$a[0][0];$x=4;$a[0][0]=&$x;$x=8;echo $r,":",$a[0][0];"#,b"1:8");}
#[test]fn mixed_key_variables(){positive(r#"<?php $a=["p"=>["k"=>2]];$p="p";$k="k";$r=&$a[$p][$k];$a[$p][$k]+=3;echo $r;"#,b"5");}
#[test]fn exact_old_alias(){positive(r#"<?php $a=[[1]];$r=&$a[0][0];"#,b"");}
#[test]fn exact_old_reverse(){positive(r#"<?php $a=[[1]];$r=2;$a[0][0]=&$r;"#,b"");}
#[test]fn r4_flat_control(){positive(r#"<?php $a=[1];$r=&$a[0];$b=$a;$b[0]=7;echo $a[0],":",$r;"#,b"7:7");}
#[test]fn r4_ordinary_nested_control(){positive(r#"<?php $a=[[1,2]];$b=$a;$b[0][0]=9;echo $a[0][0],":",$b[0][0];"#,b"1:9");}
#[test]fn reject_depth_three(){assert!(compile(r#"<?php $a=[[[1]]];$r=&$a[0][0][0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_depth_three_reverse(){assert!(compile(r#"<?php $a=[[[1]]];$r=2;$a[0][0][0]=&$r;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_ancestor_reference(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];$t=&$a;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_child_as_reference_payload(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];$t=&$a[0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_parent_as_reference_payload(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];$a[0][0]=&$a;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_ancestor_as_table_value(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];$b=$a[0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_non_homogeneous_parent(){assert!(compile(r#"<?php $a=[1,[2]];$r=&$a[1][0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_structural_parent_write(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];$a[]=[2];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_structural_parent_unset(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];unset($a[0]);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_terminal_table_payload(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];$r=[2];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_side_effect_key(){assert!(compile(r#"<?php $a=[[1]];$i=0;$r=&$a[$i][$i++];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_side_effect_rhs(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];$i=0;$a[0][$i]=$i++;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_unreachable_property(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];if(false){$o=new stdClass();}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_type_escape(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];return $a;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_reference_append(){assert!(compile(r#"<?php $a=[[1]];$r=2;$a[0][]=&$r;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_element_to_element(){assert!(compile(r#"<?php $a=[[1,2]];$r=&$a[0][0];$a[0][1]=&$a[0][0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_foreach_reference(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];foreach($a as &$x){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn unreachable_path_operand_rejected(){
    let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ElementPathAlias{dst:1,array:2,parent:3,key:99}];
    assert_eq!(execution::execute(&code,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);
}
#[test]fn unreachable_path_depth_rejected(){
    let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ElementPathAlias{dst:1,array:2,parent:3,key:4},I::ArrayPathSet{array:2,parents:vec![3,4],key:Some(4),src:0}];
    assert_eq!(execution::execute(&code,5,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);
}
#[test]fn unreachable_path_self_binding_rejected(){
    let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ElementPathAlias{dst:1,array:1,parent:2,key:3}];
    assert_eq!(execution::execute(&code,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);
}
