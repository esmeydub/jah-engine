#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Function,Instruction as I},Value};
fn check(src:&str,wanted:&[u8]){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{
        let (v,out)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(1)));assert_eq!(out.as_slice(),wanted,"{src}");
    }
}
#[test]fn ordinary_required(){check(r#"<?php function f(&$a){$a[0]+=10;$a[]=100;} $a=[50,20];f($a);echo $a[0],":",count($a);"#,b"60:3");}
#[test]fn required_active(){check(r#"<?php function f(&$a){$a[0]+=10;$a[]=100;} $a=[50,20];$r=&$a[0];f($a);echo $a[0],":",count($a),":",$r;"#,b"60:3:60");}
#[test]fn root_local(){check(r#"<?php $a=[1];$b=&$a;$r=&$a[0];$b[0]=9;echo $a[0],":",$r;"#,b"9:9");}
#[test]fn root_noop(){check(r#"<?php function f(&$x){return 1;}$a=[1];$r=&$a[0];echo f($a),":",$r;"#,b"1:1");}
#[test]fn local_root(){check(r#"<?php function f(){$a=[1];$b=&$a;$r=&$a[0];$b[0]++;return $r;}echo f();"#,b"2");}
#[test]fn single_cow(){check(r#"<?php $a=[1];$r=&$a[0];unset($r);$b=$a;$x=&$a;$x[0]=9;echo $a[0],":",$b[0];"#,b"9:1");}
#[test]fn active_cow(){check(r#"<?php $a=[1];$r=&$a[0];$b=$a;$x=&$a;$x[0]=9;echo $a[0],":",$b[0],":",$r;"#,b"9:9:9");}
#[test]fn byvalue_root(){check(r#"<?php function f($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];unset($r);$x=&$a;echo f($x),":",$a[0];"#,b"9:1");}
#[test]fn byvalue_root_active(){check(r#"<?php function f($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];$x=&$a;echo f($x),":",$a[0],":",$r;"#,b"9:9:9");}
#[test]fn copy_root(){check(r#"<?php $a=[1];$r=&$a[0];unset($r);$x=&$a;$b=$x;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn same_root_two_params(){check(r#"<?php function f(&$x,&$y){$x[0]++;$y[0]++;}$a=[1];$r=&$a[0];f($a,$a);echo $r,":",$a[0];"#,b"3:3");}
#[test]fn root_and_element(){check(r#"<?php function f(&$x,&$y){$x[0]++;$y+=10;}$a=[1];f($a,$a[0]);echo $a[0];"#,b"12");}
#[test]fn element_then_root(){check(r#"<?php function f(&$x,&$y){$x+=10;$y[0]++;}$a=[1];f($a[0],$a);echo $a[0];"#,b"12");}
#[test]fn forward_root(){check(r#"<?php function f(&$x){g($x);}function g(&$x){$x[0]++;}$a=[1];$r=&$a[0];f($a);echo $r;"#,b"2");}
#[test]fn recursive_root(){check(r#"<?php function f(&$x,$n){if($n===0){return $x[0];}$x[0]++;return f($x,$n-1);}$a=[1];$r=&$a[0];echo f($a,5),":",$r;"#,b"6:6");}
#[test]fn mutual_root(){check(r#"<?php function f(&$a,$n){if($n===0){return $a[0];}$a[0]++;return g($a,$n-1);}function g(&$a,$n){if($n===0){return $a[0];}$a[0]++;return f($a,$n-1);}$a=[1];$r=&$a[0];echo f($a,5),":",$r;"#,b"6:6");}
#[test]fn named_root(){check(r#"<?php function f(&$x,$n=2){$x[0]+=$n;}$a=[1];$r=&$a[0];f(n:4,x:$a);echo $r;"#,b"5");}
#[test]fn replace_root(){check(r#"<?php function f(&$x){$x=[7,8];}$a=[1];$r=&$a[0];$b=$a;f($a);echo $a[0],":",$b[0],":",$r,":",count($a);"#,b"7:1:1:2");}
#[test]fn assign_table_to_root(){check(r#"<?php $a=[1];$r=&$a[0];$x=&$a;$b=[5];$x=$b;$x[0]=9;echo $a[0],":",$b[0],":",$r;"#,b"9:5:1");}
#[test]fn release_unset(){check(r#"<?php $a=[1];$r=&$a[0];$b=$a;$b[1]=2;$t=&$b;unset($r,$b,$t);$c=$a;$c[0]=9;echo $a[0],":",$c[0];"#,b"1:9");}
#[test]fn release_rebind(){check(r#"<?php $a=[1];$r=&$a[0];$b=$a;$b[1]=2;$t=&$b;unset($r,$b);$x=0;$t=&$x;$c=$a;$c[0]=9;echo $a[0],":",$c[0];"#,b"1:9");}
#[test]fn release_frame(){check(r#"<?php function f(&$x){$b=[0];$b[0]=&$x;$c=&$b;}$a=[1];f($a[0]);$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn keep_other_root(){check(r#"<?php $a=[1];$r=&$a[0];$b=$a;$b[1]=2;$t=&$b;unset($r,$b);$c=$a;$c[0]=9;echo $a[0],":",$t[0],":",$c[0];"#,b"9:9:9");}
#[test]fn rebind_parameter(){check(r#"<?php function f(&$x){$b=[5];$x=&$b;$x[0]++;return $x[0];}$a=[1];$r=&$a[0];echo f($a),":",$a[0];"#,b"6:1");}
#[test]fn unset_parameter(){check(r#"<?php function f(&$x){unset($x);$x=[7];return $x[0];}$a=[1];$r=&$a[0];echo f($a),":",$a[0];"#,b"7:1");}
#[test]fn rebind_to_element(){check(r#"<?php $a=[1];$b=&$a;$b=&$a[0];$b=7;echo $a[0],":",$b;"#,b"7:7");}
#[test]fn reverse_bind_root(){check(r#"<?php $a=[1,2];$x=&$a;$r=7;$x[0]=&$r;$x[0]++;echo $a[0],":",$r;"#,b"8:8");}
#[test]fn remove_append_history(){check(r#"<?php $a=[1];$x=&$a;$r=&$x[0];$x[5]=7;unset($x[5]);$x[]=8;unset($x[0]);echo $r,":",$a[6],":",count($a);"#,b"1:8:1");}
#[test]fn mixed_binary_key(){check(r#"<?php $a=["a\0b"=>1];$x=&$a;$r=&$x["a\0b"];$x["a\0b"]+=2;echo $r,":",count($a);"#,b"3:1");}
#[test]fn missing_bind(){check(r#"<?php $a=[];$x=&$a;$r=&$x[4];$r=7;echo $a[4],":",count($a);"#,b"7:1");}
#[test]fn join_direct_or_root(){check(r#"<?php $a=[1];$b=[2];$r=&$a[0];$flag=1;if($flag){$b=&$a;}$b[0]=7;echo $a[0],":",$b[0];"#,b"7:7");}
#[test]fn join_direct_or_root_other(){check(r#"<?php $a=[1];$b=[2];$r=&$a[0];$flag=0;if($flag){$b=&$a;}$b[0]=7;echo $a[0],":",$b[0];"#,b"1:7");}
#[test]fn argument_snapshot(){check(r#"<?php function f($v,&$x){$x[0]=9;return $v[0];}$a=[1];$r=&$a[0];unset($r);echo f($a,$a),":",$a[0];"#,b"1:9");}
#[test]fn argument_snapshot_active(){check(r#"<?php function f($v,&$x){$x[0]=9;return $v[0];}$a=[1];$r=&$a[0];echo f($a,$a),":",$a[0];"#,b"9:9");}
#[test]fn gc_root_live(){check(r#"<?php function f(&$a,$n){for($i=0;$i<$n;$i++){$b=[1];$r=&$b[0];unset($b,$r);}$a[0]++;}$a=[7];$r=&$a[0];unset($r);f($a,4200);echo $a[0];"#,b"8");}
#[test]fn gc_root_release(){check(r#"<?php function f(&$x){$b=[0];$b[0]=&$x;$c=&$b;} $a=[1];for($i=0;$i<4200;$i++){f($a[0]);}$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn segment_root_active(){check(r#"<?php $a=[];for($i=0;$i<257;$i++){$a[]=$i;}$x=&$a;$r=&$x[0];$b=$x;$b[256]=99;unset($r);$x[0]=20;echo $a[0],":",$b[0],":",$a[256],":",$b[256];"#,b"20:20:256:99");}
#[test]fn segment_root_single(){check(r#"<?php $a=[];for($i=0;$i<257;$i++){$a[]=$i;}$x=&$a;$r=&$x[0];unset($r);$b=$x;$x[256]=99;$x[0]=20;echo $a[0],":",$b[0],":",$a[256],":",$b[256];"#,b"20:0:99:256");}
#[test]fn reject_root_to_scalar(){assert!(compile(r#"<?php $a=[1];$x=&$a;$r=&$a[0];$x=7;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_scalar_to_root(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$r=[2];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_as_element(){assert!(compile(r#"<?php $a=[1];$b=[2];$x=&$b;$r=&$a[0];$a[0]=&$x;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_self_cycle(){assert!(compile(r#"<?php $a=[1];$x=&$a;$r=&$a[0];$a[0]=&$x;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_as_value_element(){assert!(compile(r#"<?php $a=[1];$x=&$a;$r=&$a[0];$b=[2];$b[0]=$x;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_polymorphic_ref(){assert!(compile(r#"<?php function f(&$x){return 1;}$a=[1];$r=&$a[0];f($a);f($r);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_nested(){assert!(compile(r#"<?php $a=[[1]];$x=&$a;$r=&$a[0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_join_scalar(){assert!(compile(r#"<?php $a=[1];$x=7;$r=&$a[0];if(true){$x=&$a;}$x[0]=2;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_callee_type_change(){assert!(compile(r#"<?php function f(&$x){$x=1;}$a=[1];$r=&$a[0];f($a);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_callee_implicit_mixed_return(){assert!(compile(r#"<?php function f(&$x,$flag){if($flag){return $x;}}$a=[1];$r=&$a[0];f($a,true);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_main_array_return(){assert!(compile(r#"<?php $a=[1];$x=&$a;$r=&$a[0];return $x;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_ambiguous_byvalue(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$x=&$a;$b=($c=$x);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_undef_root(){assert!(compile(r#"<?php $a=[1];$r=&$a[0];$x=&$z;$x[0]=1;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_foreach_ref(){assert!(compile(r#"<?php $a=[1];$x=&$a;$r=&$a[0];foreach($x as &$v){$v++;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}

// Raw IR must establish the same disjoint cell classes without parser metadata.
fn raw(change:bool,cycle:bool,mode:ArrayMode)->Result<(Value,Vec<u8>),Error>{
    let f=Function{code:if change{vec![I::Const{dst:0,value:Value::Int(5)},I::Return{src:0}]}else{
        vec![I::Const{dst:1,value:Value::Int(0)},I::Const{dst:2,value:Value::Int(9)},I::ArraySet{array:0,key:Some(1),src:2},I::Return{src:2}]
    },slots:3,params:1,ref_mask:1};
    let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ArraySet{array:0,key:Some(1),src:1},I::ElementAlias{dst:2,array:0,key:1},I::BindAlias{dst:3,src:0}];
    if cycle{code.push(I::ElementBind{array:0,key:1,src:3});}
    code.extend([I::Call{dst:4,function:0,args:vec![3]},I::Clear{slot:3},I::ArrayGet{dst:4,array:0,key:1},I::Emit{src:2},I::Return{src:4}]);
    execution::execute_module(&code,5,&[f],DEFAULT_LIMITS,OUTPUT_LIMIT,mode)
}
#[test]fn raw_root_byref(){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,out)=raw(false,false,mode).unwrap();assert!(matches!(v,Value::Int(9)));assert_eq!(out.as_slice(),b"9");}}
#[test]fn raw_reject_type_change(){assert_eq!(raw(true,false,ArrayMode::Contiguous).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_reject_cycle(){assert_eq!(raw(false,true,ArrayMode::Contiguous).unwrap_err(),Error::InvalidProgram);}
