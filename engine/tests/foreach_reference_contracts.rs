#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Function,Instruction as I},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn positive(src:&str,want:&[u8]){let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(1)));assert_eq!(o.as_slice(),want);}}
#[test]fn basic_last(){positive(r#"<?php $a=[1,2,3];foreach($a as &$v){$v+=10;}$v=99;echo $a[0],":",$a[1],":",$a[2];"#,b"11:12:99");}
#[test]fn prior_copy(){positive(r#"<?php $a=[1,2];$b=$a;foreach($a as &$v){$v+=10;}echo $a[0],":",$a[1],":",$b[0],":",$b[1];"#,b"11:12:1:2");}
#[test]fn prior_active(){positive(r#"<?php $a=[1,2];$r=&$a[0];$b=$a;foreach($a as &$v){$v+=10;}echo $a[0],":",$a[1],":",$b[0],":",$b[1],":",$r;"#,b"11:12:11:2:11");}
#[test]fn prior_singleton(){positive(r#"<?php $a=[1,2];$r=&$a[0];unset($r);$b=$a;foreach($a as &$v){$v+=10;}echo $a[0],":",$a[1],":",$b[0],":",$b[1];"#,b"11:12:1:2");}
#[test]fn post_active(){positive(r#"<?php $a=[1,2];foreach($a as &$v){}$b=$a;$b[0]=8;$b[1]=9;echo $a[0],":",$a[1],":",$b[0],":",$b[1];"#,b"1:9:8:9");}
#[test]fn post_unset(){positive(r#"<?php $a=[1,2];foreach($a as &$v){}unset($v);$b=$a;$b[0]=8;$b[1]=9;echo $a[0],":",$a[1],":",$b[0],":",$b[1];"#,b"1:2:8:9");}
#[test]fn post_rebind(){positive(r#"<?php $a=[1,2];foreach($a as &$v){}$x=7;$v=&$x;$b=$a;$b[1]=9;$v=8;echo $a[1],":",$b[1],":",$x;"#,b"2:9:8");}
#[test]fn empty_scalar(){positive(r#"<?php $a=[];$v=7;$k=8;foreach($a as $k=>&$v){$v=99;}echo $v,":",$k;"#,b"7:8");}
#[test]fn empty_alias(){positive(r#"<?php $x=5;$v=&$x;$a=[];foreach($a as &$v){$v=99;}$v=9;echo $x,":",$v;"#,b"9:9");}
#[test]fn ordered_keys(){positive(r#"<?php $a=["z"=>2,-4=>3,"01"=>4,8=>5];foreach($a as $k=>&$v){echo $k,":",$v,";";$v++;}unset($v);$a[]=9;echo $a[9];"#,b"z:2;-4:3;01:4;8:5;9");}
#[test]fn binary_keys(){positive(r#"<?php $a=["k\0\xff"=>1,-2=>2,"01"=>3];$s=0;foreach($a as $k=>&$v){if($k==="k\0\xff"){$v+=5;$s++;}else{$v+=10;}}echo $s,":",$a["k\0\xff"],":",$a[-2],":",$a["01"];"#,b"1:6:12:13");}
#[test]fn continue_break(){positive(r#"<?php $a=[1,2,3,4,5];foreach($a as &$v){if($v===2){continue;}if($v===4){break;}$v+=10;}$v=99;echo $a[0],":",$a[1],":",$a[2],":",$a[3],":",$a[4];"#,b"11:2:13:99:5");}
#[test]fn continue_two_local(){positive(r#"<?php $a=[1,2];foreach($a as &$v){while(true){$v+=1;continue 2;}}echo $a[0],":",$a[1];"#,b"2:3");}
#[test]fn break_two_local(){positive(r#"<?php $a=[1,2];foreach($a as &$v){while(true){$v+=1;break 2;}}$v=7;echo $a[0],":",$a[1];"#,b"7:2");}
#[test]fn reentry(){positive(r#"<?php $a=[1,2];for($i=0;$i<3;$i++){foreach($a as &$v){$v++;}}echo $a[0],":",$a[1];"#,b"4:5");}
#[test]fn unset_inside(){positive(r#"<?php $a=[1,2];foreach($a as &$v){$v++;unset($v);}$b=$a;$b[1]=9;echo $a[0],":",$a[1],":",$b[1];"#,b"2:3:9");}
#[test]fn rebind_inside(){positive(r#"<?php $a=[1,2];$x=50;foreach($a as &$v){$v++;$v=&$x;$v+=2;}echo $a[0],":",$a[1],":",$x;"#,b"2:3:54");}
#[test]fn shared_cell(){positive(r#"<?php $a=[1,2];$r=5;$a[0]=&$r;$a[1]=&$r;foreach($a as &$v){$v++;}echo $a[0],":",$a[1],":",$r;"#,b"7:7:7");}
#[test]fn key_existing_alias(){positive(r#"<?php $a=[10,20];$k=&$a[0];foreach($a as $k=>&$v){$v+=5;}echo $a[0],":",$a[1],":",$k;"#,b"1:25:1");}
#[test]fn root_read(){positive(r#"<?php $a=[1,2];$sum=0;foreach($a as $k=>&$v){$sum+=$a[$k];$v+=1;}echo $sum,":",count($a),":",$a[1];"#,b"3:2:3");}
#[test]fn early_return(){positive(r#"<?php function f($a){foreach($a as &$v){$v+=10;return $v;}return 0;}$a=[1,2];echo f($a),":",$a[0];"#,b"11:1");}
#[test]fn array_return(){positive(r#"<?php function f($a){foreach($a as &$v){$v+=10;break;}return $a;}$a=[1,2];$b=f($a);$c=$b;$c[0]=9;echo $a[0],":",$b[0],":",$c[0];"#,b"1:11:9");}
#[test]fn array_return_inside(){positive(r#"<?php function f($a){foreach($a as &$v){$v+=10;return $a;}return $a;}$a=[1,2];$b=f($a);$c=$b;$c[0]=9;echo $a[0],":",$b[0],":",$c[0];"#,b"1:11:9");}
#[test]fn after_loop_call(){positive(r#"<?php function inc(&$x){$x++;return $x;}$a=[1,2];$v=0;foreach($a as &$v){}echo inc($v),":",$a[1];"#,b"3:3");}
#[test]fn nested_cross(){positive(r#"<?php $n=[[1]];$r=&$n[0][0];$a=[2,3];foreach($a as &$v){$v+=$r;}$r=7;echo $n[0][0],":",$a[0],":",$a[1];"#,b"7:3:4");}
#[test]fn gc_churn(){positive(r#"<?php $a=[0];for($i=0;$i<4200;$i++){$a=[$i];foreach($a as &$v){}unset($v);}echo $a[0];"#,b"4199");}
#[test]fn gc_retained(){positive(r#"<?php $b=[0];$a=[7,8];$r=&$a[0];for($i=0;$i<4200;$i++){$b=[$i];foreach($b as &$v){}unset($v);}$r=9;echo $a[0],":",$b[0];"#,b"9:4199");}
#[test]fn multiblock_prior(){positive(r#"<?php $a=[];for($i=0;$i<520;$i++){$a[]=$i;}$b=$a;foreach($a as &$v){$v+=1;}$v=999;echo $a[0],":",$a[256],":",$a[519],":",$b[0],":",$b[256],":",$b[519];"#,b"1:257:999:0:256:519");}
#[test]fn multiblock_active(){positive(r#"<?php $a=[];for($i=0;$i<520;$i++){$a[]=$i;}$r=&$a[256];$b=$a;foreach($a as &$v){$v++;}unset($v);echo $a[0],":",$b[0],":",$a[256],":",$b[256],":",$r;"#,b"1:0:257:257:257");}
#[test]fn recursive_after_loop(){positive(r#"<?php function f($n){$a=[$n];foreach($a as &$v){$v++;}unset($v);if($n>0){return $a[0]+f($n-1);}return $a[0];}echo f(3);"#,b"10");}
#[test]fn empty_after_active(){positive(r#"<?php $a=[1];$b=[];foreach($a as &$v){}foreach($b as &$v){}$v=9;echo $a[0];"#,b"9");}
#[test]fn root_release_after_loop(){positive(r#"<?php $a=[1,2];$v=0;foreach($a as &$v){}unset($a);$v=7;echo $v;"#,b"7");}
#[test]fn entry_limit_exact(){positive(r#"<?php $a=[];for($i=0;$i<4096;$i++){$a[]=$i;}foreach($a as &$v){$v++;}echo count($a),":",$a[4095];"#,b"4096:4096");}
#[test]fn multi_pass(){positive(r#"<?php $a=[1,2];foreach($a as &$v){$v++;}unset($v);foreach($a as &$x){$x+=3;}echo $a[0],":",$a[1];"#,b"5:6");}
#[test]fn byvalue_control(){positive(r#"<?php $a=[1,2];$b=$a;foreach($a as $k=>$v){$a[$k]=9;echo $v;}echo ":",$b[0],":",$a[0];"#,b"12:1:9");}
#[test]fn flat_control(){positive(r#"<?php $a=[1,2];$r=&$a[0];$b=$a;$b[0]=8;echo $a[0],":",$r;"#,b"8:8");}
#[test]fn budget_both_inside(){positive(r#"<?php function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as &$v){}return 1;}for($i=0;$i<7795;$i++){f();}echo $i;"#,b"7795");}
#[test]fn reject_temporary(){assert!(compile(r#"<?php foreach([1,2] as &$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_scalar_root(){assert!(compile(r#"<?php $a=1;foreach($a as &$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_table_root_cell(){assert!(compile(r#"<?php $a=[1];$t=&$a;foreach($t as &$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_nested_parent(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];foreach($a as &$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_value_overlap(){assert!(compile(r#"<?php $a=[1];foreach($a as &$a){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_key_overlap(){assert!(compile(r#"<?php $a=[1];foreach($a as $a=>&$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_key_value_overlap(){assert!(compile(r#"<?php $a=[1];foreach($a as $v=>&$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_reference_key(){assert!(compile(r#"<?php $a=[1];foreach($a as &$k=>&$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_append(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){$a[]=2;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_unset_entry(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){unset($a[0]);}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_reassign_root(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){$a=1;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_copy_root(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){$b=$a;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_alias_root(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){$r=&$a;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_unset(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){unset($a);}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_nested_iterator(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){foreach($a as &$x){}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_call_inside(){assert!(compile(r#"<?php function f($x){return $x;}$a=[1];foreach($a as &$v){f($v);}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_outward_break(){assert!(compile(r#"<?php $a=[1];while(true){foreach($a as &$v){break 2;}break;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_outward_continue(){assert!(compile(r#"<?php $a=[1];$i=0;while($i<1){$i++;foreach($a as &$v){continue 2;}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_byvalue_after_ref_now_admitted(){positive(r#"<?php $a=[1,2];foreach($a as &$v){}foreach($a as $v){}"#,b"");}
#[test]fn reject_byvalue_structural_after_ref(){assert!(compile(r#"<?php $a=[1,2];foreach($a as &$v){}foreach($a as $v){$a[]=3;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_undefined_after_empty(){assert!(compile(r#"<?php $a=[];foreach($a as &$v){}echo $v;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_table_payload(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){$v=[2];}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_unreachable_structural(){assert!(compile(r#"<?php $a=[1];if(false){foreach($a as &$v){$a[]=2;}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_uncalled_structural(){assert!(compile(r#"<?php function f(){$a=[1];foreach($a as &$v){unset($a);}}$a=[1];foreach($a as &$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn runtime_too_many_entries(){let p=compile(r#"<?php $a=[];for($i=0;$i<4097;$i++){$a[]=$i;}foreach($a as &$v){}"#.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test]fn runtime_too_long_key(){let p=compile(r#"<?php $a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as &$v){}"#.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test]fn runtime_budget_both_outside(){let p=compile(r#"<?php function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as &$v){}return 1;}for($i=0;$i<8034;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test]fn exact_accumulation_contiguous(){let p=compile(r#"<?php function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as &$v){}return 1;}for($i=0;$i<8033;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();let(_,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous).unwrap();assert_eq!(o.as_slice(),b"8033");let p=compile(r#"<?php function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as &$v){}return 1;}for($i=0;$i<8034;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous).unwrap_err(),Error::ResourceLimit);}
#[test]fn exact_accumulation_segmented(){let p=compile(r#"<?php function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as &$v){}return 1;}for($i=0;$i<7795;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();let(_,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Segmented).unwrap();assert_eq!(o.as_slice(),b"7795");let p=compile(r#"<?php function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as &$v){}return 1;}for($i=0;$i<7796;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Segmented).unwrap_err(),Error::ResourceLimit);}
// Raw IR is a public interface; validate all region topology before execution.
fn raw_prefix()->Vec<I>{vec![I::ArrayNew{dst:0},I::Const{dst:3,value:Value::Int(7)},I::ArraySet{array:0,key:None,src:3},I::ForeachRefStart{array:0,cursor:1},I::ForeachRefNext{array:0,cursor:1,key:None,value:2,end:7},I::Emit{src:2},I::Jump{target:4},I::ForeachRefEnd{cursor:1},I::Return{src:3}]}
#[test]fn raw_valid(){for mode in MODES{let(v,o)=execution::execute_with_array_mode(&raw_prefix(),4,DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(7)));assert_eq!(o.as_slice(),b"7");}}
#[test]fn raw_invalid_target_even_unreachable(){let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ForeachRefNext{array:0,cursor:1,key:None,value:2,end:99}];assert_eq!(execution::execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidTarget);}
#[test]fn raw_overlapping_destinations(){let mut c=raw_prefix();c[4]=I::ForeachRefNext{array:0,cursor:1,key:Some(2),value:2,end:7};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_entry_skips_start(){let mut c=raw_prefix();c[2]=I::Jump{target:4};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_jump_skips_cleanup(){let mut c=raw_prefix();c[5]=I::Jump{target:8};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_jump_reinitializes_cursor_inside(){let mut c=raw_prefix();c[5]=I::Jump{target:3};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_cursor_written_in_body(){let mut c=raw_prefix();c[5]=I::Const{dst:1,value:Value::Int(0)};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_cursor_read_after_end(){let mut c=raw_prefix();c[8]=I::Return{src:1};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_cursor_parameter(){let f=Function{code:raw_prefix(),slots:4,params:2,ref_mask:0};let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0}];assert_eq!(execution::execute_module(&code,1,&[f],DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_unreachable_structural_write(){let mut c=raw_prefix();c[1]=I::Return{src:3};c[5]=I::ArraySet{array:0,key:None,src:2};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_wrong_cleanup(){let mut c=raw_prefix();c[7]=I::ForeachRefEnd{cursor:3};assert_eq!(execution::execute(&c,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_invalid_cursor_even_unreachable(){let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ForeachRefEnd{cursor:9}];assert_eq!(execution::execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
