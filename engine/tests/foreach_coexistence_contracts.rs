#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Function,Instruction as I},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn positive(src:&str,want:&[u8]){let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(1)));assert_eq!(o.as_slice(),want);}}
#[test]fn retained(){positive(r#"<?php $a=[1,2,3,4];$v=0;foreach($a as &$v){}foreach($a as $v){echo $v;}echo ":",$a[3],":",$v;"#,b"1233:3:3");}
#[test]fn unset_before_value(){positive(r#"<?php $a=[1,2,3,4];foreach($a as &$v){}unset($v);foreach($a as $v){echo $v;}echo ":",$a[3];"#,b"1234:4");}
#[test]fn value_then_reference(){positive(r#"<?php $a=[1,2,3];$v=0;$s=0;foreach($a as $v){$s+=$v;}foreach($a as &$v){$v+=10;}$v=99;echo $s,":",$a[0],":",$a[1],":",$a[2];"#,b"6:11:12:99");}
#[test]fn value_fetch_not_rebind(){positive(r#"<?php $a=[1,2];$r=&$a[0];$v=0;foreach($a as $v){}$v=7;echo $a[0],":",$a[1],":",$r,":",$v;"#,b"1:2:1:7");}
#[test]fn prior_copy_active_last(){positive(r#"<?php $a=[1,2,3];$v=0;foreach($a as &$v){}$b=$a;foreach($b as $v){echo $v;}echo ":",$a[2],":",$b[2];"#,b"122:2:2");}
#[test]fn prior_copy_before_ref(){positive(r#"<?php $a=[1,2,3];$b=$a;$v=0;foreach($a as &$v){$v+=10;}foreach($b as $v){echo $v;}echo ":",$a[2],":",$b[2];"#,b"123:3:3");}
#[test]fn post_unset_separation(){positive(r#"<?php $a=[1,2];foreach($a as &$v){}unset($v);foreach($a as $v){}$b=$a;$b[1]=9;echo $a[1],":",$b[1];"#,b"2:9");}
#[test]fn post_active_separation(){positive(r#"<?php $a=[1,2,3];$v=0;foreach($a as &$v){}foreach($a as $v){}$b=$a;$b[0]=8;$b[2]=9;echo $a[0],":",$a[2],":",$b[0],":",$b[2],":",$v;"#,b"1:9:8:9:9");}
#[test]fn singleton_prior_copy(){positive(r#"<?php $a=[1,2,3];$r=&$a[0];unset($r);$b=$a;foreach($a as $v){$v+=10;}foreach($a as &$r){$r++;}unset($r);echo $a[0],":",$a[1],":",$a[2],":",$b[0],":",$b[1],":",$b[2];"#,b"2:3:4:1:2:3");}
#[test]fn live_payload_not_eager(){positive(r#"<?php $a=[1,2,3];$r=&$a[2];foreach($a as $v){echo $v;$r=9;}echo ":",$a[2];"#,b"129:9");}
#[test]fn key_alias_future_entry(){positive(r#"<?php $a=[10,20];$k=&$a[1];foreach($a as $k=>$v){echo $k,":",$v,";";}echo $a[1];"#,b"0:10;1:0;1");}
#[test]fn key_value_distinct_slots_same_cell(){positive(r#"<?php $a=["x"=>10,"y"=>20];$x=0;$k=&$x;$v=&$x;$r=&$a["x"];foreach($a as $k=>$v){echo $k,":",$v,";";}echo $x;"#,b"x:x;y:y;y");}
#[test]fn key_alias_same_value_source(){positive(r#"<?php $a=[10,20];$k=&$a[0];foreach($a as $k=>$v){echo $v,";";}echo $a[0];"#,b"10;20;1");}
#[test]fn mixed_binary_order(){positive(r#"<?php $a=["k\0\xff"=>1,-2=>2,"01"=>3];foreach($a as $k=>&$v){$v++;}unset($v);foreach($a as $k=>$v){if($k==="k\0\xff"){echo "B:",$v,";";}else{echo $k,":",$v,";";}}"#,b"B:2;-2:3;01:4;");}
#[test]fn binary_payload(){positive(r#"<?php $a=["x\0\xff","y\0\xfe"];$v="";foreach($a as &$v){}foreach($a as $v){if($v==="x\0\xff"){echo 1;}else{echo 0;}}echo ":",$a[1]==="x\0\xff";"#,b"11:1");}
#[test]fn empty_preserves_destination(){positive(r#"<?php $a=[5];$b=[];$v=0;$k=8;foreach($a as &$v){}foreach($b as $k=>$v){}$v=9;echo $a[0],":",$k;"#,b"9:8");}
#[test]fn empty_value_then_ref(){positive(r#"<?php $a=[];$b=[3];$v=7;$k=8;foreach($a as $k=>$v){}echo $v,":",$k,":";foreach($b as &$v){$v++;}echo $b[0];"#,b"7:8:4");}
#[test]fn rebind_before_value(){positive(r#"<?php $a=[1,2];$v=0;foreach($a as &$v){}$x=7;$v=&$x;foreach($a as $v){}$v=9;echo $a[1],":",$x;"#,b"2:9");}
#[test]fn unset_inside_value(){positive(r#"<?php $a=[1,2,3];$v=0;foreach($a as &$v){}foreach($a as $v){echo $v;unset($v);}echo ":",$a[2];"#,b"121:1");}
#[test]fn rebind_inside_value(){positive(r#"<?php $a=[1,2,3];$v=0;$x=7;foreach($a as &$v){}foreach($a as $v){echo $v;$v=&$x;}$v=8;echo ":",$a[2],":",$x;"#,b"121:1:8");}
#[test]fn continue_break(){positive(r#"<?php $a=[1,2,3,4];$v=0;foreach($a as &$v){}foreach($a as $k=>$v){if($k===0){continue;}if($k===2){break;}echo $v;}$v=9;echo ":",$a[3];"#,b"2:9");}
#[test]fn continue_two_local(){positive(r#"<?php $a=[1,2];$r=&$a[0];$s=0;foreach($a as $v){while(true){$s+=$v;continue 2;}}echo $s;"#,b"3");}
#[test]fn break_two_local(){positive(r#"<?php $a=[1,2];$r=&$a[0];$s=0;foreach($a as $v){while(true){$s+=$v;break 2;}}$b=$a;unset($r);$b[0]=9;echo $s,":",$a[0],":",$b[0];"#,b"1:1:9");}
#[test]fn branches_ref_then_value(){positive(r#"<?php $a=[1,2];$v=0;for($i=0;$i<2;$i++){if($i===0){foreach($a as &$v){$v++;}}else{foreach($a as $v){echo $v;}}}echo ":",$a[1];"#,b"22:2");}
#[test]fn branches_value_then_ref(){positive(r#"<?php $a=[1,2];$v=0;for($i=0;$i<2;$i++){if($i===0){foreach($a as $v){echo $v;}}else{foreach($a as &$v){$v++;}}}echo ":",$a[1];"#,b"12:3");}
#[test]fn outside_call(){positive(r#"<?php function inc(&$x){$x++;return $x;}$a=[1,2];$v=0;foreach($a as &$v){}foreach($a as $v){}echo inc($v),":",$a[1];"#,b"2:2");}
#[test]fn across_function_bodies(){positive(r#"<?php function total($a){$s=0;foreach($a as $v){$s+=$v;}return $s;}$a=[1,2];foreach($a as &$v){$v++;}unset($v);echo total($a);"#,b"5");}
#[test]fn array_return_inside_value(){positive(r#"<?php function f($a){$v=0;foreach($a as &$v){}foreach($a as $v){return $a;}return $a;}$a=[1,2];$b=f($a);$c=$b;$c[1]=9;echo $a[1],":",$b[1],":",$c[1];"#,b"2:1:9");}
#[test]fn scalar_return_inside_value(){positive(r#"<?php function f($a){$v=0;foreach($a as &$v){$v++;}foreach($a as $v){return $v;}return 0;}$a=[1,2];echo f($a),":",$a[1];"#,b"2:2");}
#[test]fn return_after_value(){positive(r#"<?php function f($a){$v=0;foreach($a as &$v){}foreach($a as $v){}return $a;}$a=[1,2];$b=f($a);$c=$b;$c[1]=9;echo $a[1],":",$b[1],":",$c[1];"#,b"2:1:9");}
#[test]fn recursive_outside(){positive(r#"<?php function f($n){$a=[$n];$v=0;foreach($a as $v){$v++;}foreach($a as &$v){$v++;}unset($v);if($n>0){return $a[0]+f($n-1);}return $a[0];}echo f(3);"#,b"10");}
#[test]fn gc_pressure_active_snapshot(){positive(r#"<?php $a=[7];$v=0;foreach($a as &$v){}foreach($a as $v){for($i=0;$i<4200;$i++){$x=$i;$r=&$x;unset($x,$r);}echo $v;}$v=9;echo ":",$a[0];"#,b"7:9");}
#[test]fn multiblock_retained(){positive(r#"<?php $a=[];for($i=0;$i<520;$i++){$a[]=$i;}$r=&$a[256];$b=$a;$v=0;foreach($a as &$v){$v++;}foreach($a as $v){}echo $a[0],":",$b[0],":",$a[256],":",$b[256],":",$a[518],":",$a[519],":",$b[519],":",$r;"#,b"1:0:257:257:519:519:519:257");}
#[test]fn distal_active_value(){positive(r#"<?php $a=[];for($i=0;$i<520;$i++){$a[]=$i;}$r=&$a[519];$b=$a;$b[0]=9;foreach($b as $v){$r=999;}echo $a[0],":",$b[0],":",$b[519],":",$r;"#,b"0:9:999:999");}
#[test]fn nested_scalar_cross(){positive(r#"<?php $n=[[2]];$r=&$n[0][0];$a=[1,2];$v=0;foreach($a as &$v){$v+=$r;}foreach($a as $v){$r=$v;}echo $n[0][0],":",$a[0],":",$a[1];"#,b"3:3:3");}
#[test]fn ordinary_snapshot_control(){positive(r#"<?php $a=[1,2];$b=$a;foreach($a as $k=>$v){$a[$k]=9;echo $v;}echo ":",$b[0],":",$a[0];"#,b"12:1:9");}
#[test]fn entry_limit_value(){positive(r#"<?php $a=[];for($i=0;$i<4096;$i++){$a[]=$i;}$r=&$a[0];$s=0;foreach($a as $v){$s+=$v;}echo $s;"#,b"8386560");}
#[test]fn reject_temporary_closed(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach([1,2] as $v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_scalar_source(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$b=1;foreach($b as $v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_table_root_cell(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$t=&$a;foreach($t as $v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_nested_source(){assert!(compile(r#"<?php $a=[[1]];$r=&$a[0][0];foreach($a as $v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_destination(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $a){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_key(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $a=>$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_same_destination_slot(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $v=>$v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_append_active(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $v){$a[]=2;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_unset_active(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $v){unset($a);}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_rebind(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $v){$x=&$a;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_copy(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];foreach($a as $v){$b=$a;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_nested_iterators(){assert!(compile(r#"<?php $a=[1];foreach($a as &$v){foreach($a as $x){}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_nested_iterators_reverse(){assert!(compile(r#"<?php $a=[1];foreach($a as $v){foreach($a as &$x){}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_distinct_nested_iterators(){assert!(compile(r#"<?php $a=[1];$b=[2];foreach($a as &$v){foreach($b as $x){}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_active_call(){assert!(compile(r#"<?php function f($x){return $x;}$a=[1];$r=&$a[0];foreach($a as $v){f($v);}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_outer_break(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];while(true){foreach($a as $v){break 2;}break;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_outer_continue(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];for($i=0;$i<1;$i++){foreach($a as $v){continue 2;}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_undefined_after_empty(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$b=[];foreach($b as $v){}echo $v;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_table_destination(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$b=[2];$v=&$b;foreach($a as $v){}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_dead_structural(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];if(false){foreach($a as $v){$a[]=2;}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_uncalled_structural(){assert!(compile(r#"<?php function f(){$a=[1];foreach($a as $v){$a[]=2;}}$a=[1];$r=&$a[0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn runtime_entry_limit(){let p=compile(r#"<?php $a=[];for($i=0;$i<4097;$i++){$a[]=$i;}$r=&$a[0];foreach($a as $v){}"#.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test]fn runtime_key_limit(){let p=compile(r#"<?php $a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];$r=&$a["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"];foreach($a as $v){}"#.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::ResourceLimit);}}
#[test]fn accumulated_contiguous(){let p=compile(r#"<?php function anchor(){$a=[1];foreach($a as &$v){}return 1;}function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as $v){}return 1;}for($i=0;$i<10698;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();let(_,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous).unwrap();assert_eq!(o.as_slice(),b"10698");let p=compile(r#"<?php function anchor(){$a=[1];foreach($a as &$v){}return 1;}function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as $v){}return 1;}for($i=0;$i<10699;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous).unwrap_err(),Error::ResourceLimit);}
#[test]fn accumulated_segmented(){let p=compile(r#"<?php function anchor(){$a=[1];foreach($a as &$v){}return 1;}function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as $v){}return 1;}for($i=0;$i<10280;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();let(_,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Segmented).unwrap();assert_eq!(o.as_slice(),b"10280");let p=compile(r#"<?php function anchor(){$a=[1];foreach($a as &$v){}return 1;}function f(){$a=["kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"=>1];foreach($a as $v){}return 1;}for($i=0;$i<10281;$i++){f();}echo $i;"#.as_bytes(),DEFAULT_LIMITS).unwrap();assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Segmented).unwrap_err(),Error::ResourceLimit);}
// Raw public IR must prove initialization, separate cursor/owner, exact region
// topology and cleanup even for dead code. The ordinary ForeachNext path
// cannot be inserted into this domain as a bypass.
fn raw()->Vec<I>{vec![I::ArrayNew{dst:0},I::Const{dst:4,value:Value::Int(7)},I::ArraySet{array:0,key:None,src:4},I::ForeachValueStart{array:0,snapshot:1,cursor:2},I::ForeachValueNext{snapshot:1,cursor:2,key:None,value:3,end:7},I::Emit{src:3},I::Jump{target:4},I::ForeachValueEnd{snapshot:1,cursor:2},I::Return{src:4}]}
fn invalid(c:&[I]){assert_eq!(execution::execute(c,5,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_valid(){for mode in MODES{let(v,o)=execution::execute_with_array_mode(&raw(),5,DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(7)));assert_eq!(o.as_slice(),b"7");}}
#[test]fn raw_start_alias_owner_cursor(){let mut c=raw();c[3]=I::ForeachValueStart{array:0,snapshot:1,cursor:1};invalid(&c);}
#[test]fn raw_cursor_as_key(){let mut c=raw();c[4]=I::ForeachValueNext{snapshot:1,cursor:2,key:Some(2),value:3,end:7};invalid(&c);}
#[test]fn raw_root_as_destination(){let mut c=raw();c[4]=I::ForeachValueNext{snapshot:1,cursor:2,key:None,value:0,end:7};invalid(&c);}
#[test]fn raw_owner_as_destination(){let mut c=raw();c[4]=I::ForeachValueNext{snapshot:1,cursor:2,key:None,value:1,end:7};invalid(&c);}
#[test]fn raw_owner_escape(){let mut c=raw();c[5]=I::Return{src:1};invalid(&c);}
#[test]fn raw_cursor_write(){let mut c=raw();c[5]=I::Const{dst:2,value:Value::Int(0)};invalid(&c);}
#[test]fn raw_owner_clear(){let mut c=raw();c[5]=I::Clear{slot:1};invalid(&c);}
#[test]fn raw_jump_skips_start(){let mut c=raw();c[2]=I::Jump{target:4};invalid(&c);}
#[test]fn raw_jump_skips_cleanup(){let mut c=raw();c[5]=I::Jump{target:8};invalid(&c);}
#[test]fn raw_jump_reinitializes(){let mut c=raw();c[5]=I::Jump{target:3};invalid(&c);}
#[test]fn raw_wrong_family_cleanup(){let mut c=raw();c[7]=I::ForeachRefEnd{cursor:2};invalid(&c);}
#[test]fn raw_wrong_owner_cleanup(){let mut c=raw();c[7]=I::ForeachValueEnd{snapshot:0,cursor:2};invalid(&c);}
#[test]fn raw_hidden_read_after_end(){let mut c=raw();c[8]=I::Return{src:1};invalid(&c);}
#[test]fn raw_parameter_owner(){let f=Function{code:raw(),slots:5,params:2,ref_mask:0};let c=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0}];assert_eq!(execution::execute_module(&c,1,&[f],DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_dead_structural(){let mut c=raw();c[1]=I::Return{src:4};c[5]=I::ArraySet{array:0,key:None,src:3};invalid(&c);}
#[test]fn raw_dead_slot(){let mut c=raw();c[1]=I::Return{src:4};c[5]=I::Emit{src:8};assert_eq!(execution::execute(&c,5,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
#[test]fn raw_dead_target(){let mut c=raw();c[1]=I::Return{src:4};c[4]=I::ForeachValueNext{snapshot:1,cursor:2,key:None,value:3,end:99};assert_eq!(execution::execute(&c,5,DEFAULT_LIMITS).unwrap_err(),Error::InvalidTarget);}
#[test]fn raw_legacy_bypass(){let mut c=raw();c[4]=I::ForeachNext{snapshot:1,cursor:2,key:None,value:3,end:7};invalid(&c);}
#[test]fn raw_fuel(){let mut limits=DEFAULT_LIMITS;limits.steps=5;assert_eq!(execution::execute_with_array_mode(&raw(),5,limits,OUTPUT_LIMIT,ArrayMode::Contiguous).unwrap_err(),Error::StepLimit);}
#[test]fn compiler_ordinary_value_unchanged(){let p=compile(b"<?php $a=[1];foreach($a as $v){echo $v;}",DEFAULT_LIMITS).unwrap();assert!(p.instructions().iter().any(|i|matches!(i,I::ForeachNext{..})));assert!(!p.instructions().iter().any(|i|matches!(i,I::ForeachValueStart{..})));}
#[test]fn compiler_coexistence_uses_closed_instructions(){let p=compile(b"<?php $a=[1];foreach($a as &$v){}foreach($a as $v){}",DEFAULT_LIMITS).unwrap();assert!(p.instructions().iter().any(|i|matches!(i,I::ForeachRefStart{..})));assert!(p.instructions().iter().any(|i|matches!(i,I::ForeachValueStart{..})));assert!(!p.instructions().iter().any(|i|matches!(i,I::ForeachNext{..})));}
