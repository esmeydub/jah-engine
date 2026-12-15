#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Function,Instruction as I},Value};
fn check(src:&str,wanted:&[u8]){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap_or_else(|e|panic!("{src}: {e:?}"));
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{
        let (v,out)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_or_else(|e|panic!("{src}: {e:?}"));
        assert!(matches!(v,Value::Int(1)));assert_eq!(out.as_slice(),wanted,"{src}");
    }
}
#[test]fn required_active(){check(r#"<?php function f(&$a){$a[0]+=10;$a[]=100;return $a;}$a=[50,20];$r=&$a[0];$b=f($a);$b[0]=90;echo $a[0],":",$b[0],":",$r,":",count($b);"#,b"90:90:90:3");}
#[test]fn required_single(){check(r#"<?php function f(&$a){$a[0]+=10;$a[]=100;return $a;}$a=[50,20];$r=&$a[0];unset($r);$b=f($a);$b[0]=90;echo $a[0],":",$b[0],":",count($a);"#,b"60:90:3");}
#[test]fn ordinary(){check(r#"<?php function f($n){return [$n,2];}$a=f(1);$b=f(3);$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn historic_value_discard(){check(r#"<?php function f($a){return $a;}$a=[1];$r=&$a[0];f($a);echo $r;"#,b"1");}
#[test]fn historic_literal_discard(){check(r#"<?php function f(&$x){return [1];}$a=[1];f($a[0]);echo $a[0];"#,b"1");}
#[test]fn historic_uncalled(){check(r#"<?php function f(){return [1];}$a=[1];$r=&$a[0];echo $r;"#,b"1");}
#[test]fn historic_root_discard(){check(r#"<?php function f(&$x){return $x;}$a=[1];$r=&$a[0];f($a);echo $r;"#,b"1");}
#[test]fn local_single(){check(r#"<?php function f(){$a=[1];$r=&$a[0];return $a;}$a=f();$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn local_root(){check(r#"<?php function f(){$a=[1];$t=&$a;$r=&$a[0];return $t;}$a=f();$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn local_multiple(){check(r#"<?php function f(){$a=[1,2];$r=&$a[0];$a[1]=&$r;return $a;}$a=f();$b=$a;$b[0]=9;echo $a[0],":",$a[1],":",$b[0],":",$b[1];"#,b"9:9:9:9");}
#[test]fn local_unset(){check(r#"<?php function f(){$a=[1,2];$r=&$a[0];unset($r);return $a;}$a=f();$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn return_external_link(){check(r#"<?php function f(&$x){$b=[0];$b[0]=&$x;$t=&$b;return $t;}$a=[1];$b=f($a[0]);$b[0]=9;unset($b);$c=$a;$c[0]=8;echo $a[0],":",$c[0];"#,b"9:8");}
#[test]fn discard_external_link(){check(r#"<?php function f(&$x){$b=[0];$b[0]=&$x;$t=&$b;return $t;}$a=[1];f($a[0]);$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn root_rebind(){check(r#"<?php function f(&$x){$b=[5];$x=&$b;return $x;}$a=[1];$r=&$a[0];$b=f($a);$b[0]=7;echo $a[0],":",$b[0],":",$r;"#,b"1:7:1");}
#[test]fn root_unset(){check(r#"<?php function f(&$x){unset($x);$x=[5];return $x;}$a=[1];$r=&$a[0];$b=f($a);$b[0]=7;echo $a[0],":",$b[0],":",$r;"#,b"1:7:1");}
#[test]fn write_existing_root(){check(r#"<?php function f(){return [7,8];}$a=[1];$r=&$a[0];$x=&$a;$x=f();$x[0]++;echo $a[0],":",count($a),":",$r;"#,b"8:2:1");}
#[test]fn byvalue_active(){check(r#"<?php function f($a){$a[0]=9;return $a;}$a=[1];$r=&$a[0];$b=f($a);echo $a[0],":",$b[0],":",$r;"#,b"9:9:9");}
#[test]fn byvalue_single(){check(r#"<?php function f($a){$a[0]=9;return $a;}$a=[1];$r=&$a[0];unset($r);$b=f($a);echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn forward(){check(r#"<?php function f($a){return g($a);}function g($a){$a[0]++;return $a;}$a=[1];$r=&$a[0];unset($r);$b=f($a);echo $a[0],":",$b[0];"#,b"1:2");}
#[test]fn forward_arg(){check(r#"<?php function f(){$a=[1];$r=&$a[0];return $a;}function g($a){$a[0]++;return $a;}$b=g(f());echo $b[0];"#,b"2");}
#[test]fn count_result(){check(r#"<?php function f(&$x){$b=[0,2];$b[0]=&$x;return $b;}$a=[1];echo count(f($a[0]));$b=$a;$b[0]=9;echo ":",$a[0],":",$b[0];"#,b"2:1:9");}
#[test]fn recursive_value(){check(r#"<?php function f($a,$n){if($n===0){return $a;}$a[0]++;return f($a,$n-1);}$a=[1];$r=&$a[0];unset($r);$b=f($a,6);echo $a[0],":",$b[0];"#,b"1:7");}
#[test]fn recursive_root(){check(r#"<?php function f(&$a,$n){if($n===0){return $a;}$a[0]++;return f($a,$n-1);}$a=[1];$r=&$a[0];$b=f($a,6);$b[0]++;echo $a[0],":",$b[0],":",$r;"#,b"8:8:8");}
#[test]fn mutual(){check(r#"<?php function f(&$a,$n){if($n===0){return $a;}$a[0]++;return g($a,$n-1);}function g(&$a,$n){if($n===0){return $a;}$a[0]++;return f($a,$n-1);}$a=[1];$r=&$a[0];$b=f($a,6);echo $b[0],":",$r;"#,b"7:7");}
#[test]fn branch(){check(r#"<?php function f($flag){if($flag){$a=[1];$r=&$a[0];return $a;}return [2];}$a=f(true);$b=f(false);echo $a[0],":",$b[0];"#,b"1:2");}
#[test]fn mixed_keys_history(){check(r#"<?php function f(){$a=["x"=>1,5=>2];$r=&$a["x"];unset($a[5]);return $a;}$a=f();$a[]=8;echo $a["x"],":",$a[6],":",count($a);"#,b"1:8:2");}
#[test]fn named_root(){check(r#"<?php function f(&$a,$n=2){$a[0]+=$n;return $a;}$a=[1];$r=&$a[0];$b=f(n:4,a:$a);echo $b[0],":",$r;"#,b"5:5");}
#[test]fn frame_reuse(){check(r#"<?php function f($x){$a=[$x];$r=&$a[0];return $a;}$a=f(1);$b=f(2);$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn gc_return_live(){check(r#"<?php function f($n){$a=[7];$r=&$a[0];for($i=0;$i<$n;$i++){$b=[1];$s=&$b[0];unset($b,$s);}return $a;}$a=f(4200);$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"7:9");}
#[test]fn gc_return_repeated(){check(r#"<?php function f(&$x){$b=[0];$b[0]=&$x;$t=&$b;return $t;}$a=[1];for($i=0;$i<4200;$i++){f($a[0]);}$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn segment_distant(){check(r#"<?php function f($a){$r=&$a[0];unset($r);return $a;}$a=[];for($i=0;$i<257;$i++){$a[]=$i;}$b=f($a);$b[256]=99;$b[0]=7;echo $a[0],":",$b[0],":",$a[256],":",$b[256];"#,b"0:7:256:99");}
#[test]fn two_results_active(){check(r#"<?php function f(&$a){return $a;}$a=[1];$r=&$a[0];$b=f($a);$c=f($a);$b[0]=9;unset($r,$b);$c[0]=8;echo $a[0],":",$c[0];"#,b"9:8");}
#[test]fn reject_mixed_explicit(){assert!(compile(r#"<?php function f($a,$flag){if($flag){return $a;}return 1;}$a=[1];$r=&$a[0];$b=f($a,true);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_mixed_implicit(){assert!(compile(r#"<?php function f(&$a,$flag){if($flag){return $a;}}$a=[1];$r=&$a[0];$b=f($a,true);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_nested_result(){assert!(compile(r#"<?php function f(&$x){return [[1]];}$a=[1];f($a[0]);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_uncalled_nested(){assert!(compile(r#"<?php function f(){return [[1]];}$a=[1];$r=&$a[0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_main_heap_escape(){assert!(compile(r#"<?php function f(){$a=[1];$r=&$a[0];return $a;}$a=f();return $a;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_result_to_scalar_cell(){assert!(compile(r#"<?php function f(){return [1];}$a=[1];$r=&$a[0];$r=f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_array_result_emit(){assert!(compile(r#"<?php function f(){return [1];}$a=[1];$r=&$a[0];echo f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_result_nested_value(){assert!(compile(r#"<?php function f(){return [1];}$a=[1];$r=&$a[0];$a[0]=f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_result_alias_cycle(){assert!(compile(r#"<?php function f(){$a=[1];$x=&$a;$a[0]=&$x;return $a;}$b=f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_unproven_index_consumer(){assert!(compile(r#"<?php function f(){$a=[1];$r=&$a[0];return $a;}echo f()[0];"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_ambiguous_assignment(){assert!(compile(r#"<?php function f(){$a=[1];$r=&$a[0];return $a;}$b=($c=f());"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_return_by_reference(){assert!(compile(r#"<?php function &f(){$a=[1];$r=&$a[0];return $a;}$b=&f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_polymorphic_input(){assert!(compile(r#"<?php function f($a){return $a;}$a=[1];$r=&$a[0];$b=f($a);$c=f(1);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_unanchored_recursion(){assert!(compile(r#"<?php function f(){return f();}function g(){$a=[1];$r=&$a[0];return $a;}$a=g();$b=f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}

// Raw IR: result from a direct table owner or a table-reference parameter.
// A caller may write that result to a named semantic owner or root cell.
fn raw(root:bool,main_escape:bool,bad_dest:bool,mode:ArrayMode)->Result<(Value,Vec<u8>),Error>{
    let f=Function{code:vec![I::Return{src:0}],slots:1,params:1,ref_mask:if root{1}else{0}};
    let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ArraySet{array:0,key:Some(1),src:1},I::ElementAlias{dst:2,array:0,key:1}];
    if root{code.push(I::BindAlias{dst:3,src:0});}else{code.push(I::Copy{dst:3,src:0});}
    let dst=if bad_dest{2}else{4};
    code.extend([I::Call{dst,function:0,args:vec![3]},I::Clear{slot:3},I::Const{dst:5,value:Value::Int(9)},I::ArraySet{array:4,key:Some(1),src:5},I::Emit{src:2},I::Return{src:if main_escape{4}else{5}}]);
    execution::execute_module(&code,6,&[f],DEFAULT_LIMITS,OUTPUT_LIMIT,mode)
}
#[test]fn raw_owner_return(){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,out)=raw(false,false,false,mode).unwrap();assert!(matches!(v,Value::Int(9)));assert_eq!(out.as_slice(),b"9");}}
#[test]fn raw_root_return(){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,out)=raw(true,false,false,mode).unwrap();assert!(matches!(v,Value::Int(9)));assert_eq!(out.as_slice(),b"9");}}
#[test]fn raw_escape_rejected(){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{assert_eq!(raw(true,true,false,mode).unwrap_err(),Error::InvalidProgram);}}
#[test]fn raw_scalar_cell_rejected(){for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{assert_eq!(raw(true,false,true,mode).unwrap_err(),Error::InvalidProgram);}}
#[test]fn result_move_proven(){let p=compile(b"<?php function f(){$a=[1];$r=&$a[0];return $a;}$a=f();echo $a[0];",DEFAULT_LIMITS).unwrap();let code=p.instructions();let result=code.iter().find_map(|i|if let I::Call{dst,..}=i{Some(*dst)}else{None}).unwrap();assert!(code.iter().any(|i|matches!(i,I::MoveTemporary{src,..} if *src==result)));}
#[test]fn result_count_cleared(){let p=compile(b"<?php function f(){$a=[1];$r=&$a[0];return $a;}echo count(f());",DEFAULT_LIMITS).unwrap();let code=p.instructions();let result=code.iter().find_map(|i|if let I::Call{dst,..}=i{Some(*dst)}else{None}).unwrap();assert!(code.windows(2).any(|pair|matches!((&pair[0],&pair[1]),(I::ArrayCount{array,..},I::Clear{slot}) if *array==result&&*slot==result)));}
#[test]fn raw_return_writes_root_cell(){
    let f=Function{code:vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(7)},I::ArraySet{array:0,key:None,src:1},I::Return{src:0}],slots:2,params:0,ref_mask:0};
    let code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ArraySet{array:0,key:Some(1),src:1},I::ElementAlias{dst:2,array:0,key:1},I::BindAlias{dst:3,src:0},I::Call{dst:0,function:0,args:vec![]},I::ArrayGet{dst:4,array:3,key:1},I::Emit{src:2},I::Return{src:4}];
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let (v,out)=execution::execute_module(&code,5,std::slice::from_ref(&f),DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(7)));assert_eq!(out.as_slice(),b"0");}
}
#[test]fn raw_mixed_return_rejected(){
    let f=Function{code:vec![I::JumpIfFalse{src:0,target:3},I::ArrayNew{dst:1},I::Return{src:1},I::Const{dst:1,value:Value::Int(2)},I::Return{src:1}],slots:2,params:1,ref_mask:0};
    let code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ArraySet{array:0,key:Some(1),src:1},I::ElementAlias{dst:2,array:0,key:1},I::Const{dst:3,value:Value::Bool(true)},I::Call{dst:4,function:0,args:vec![3]},I::Clear{slot:3},I::Return{src:1}];
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{assert_eq!(execution::execute_module(&code,5,std::slice::from_ref(&f),DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::InvalidProgram);}
}
