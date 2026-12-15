#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::ArrayMode,Value};
fn check(src:&str,wanted:&[u8]){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{
        let (v,out)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(1)));assert_eq!(out.as_slice(),wanted);
    }
}
#[test]fn local_only(){check(r#"<?php function f(){$a=[1];$r=&$a[0];$r++;return $a[0];}echo f();"#,b"2");}
#[test]fn local_rebind(){check(r#"<?php function f(&$x){$a=[1];$x=&$a[0];$x++;return $a[0];}$a=[7];echo f($a[0]),":",$a[0];"#,b"2:7");}
#[test]fn local_bind_parameter(){check(r#"<?php function f(&$x){$a=[0];$a[0]=&$x;$a[0]+=2;} $a=[7];f($a[0]);echo $a[0];"#,b"9");}
#[test]fn byvalue_plain(){check(r#"<?php function f($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];unset($r);echo f($a),":",$a[0];"#,b"9:1");}
#[test]fn byvalue_active(){check(r#"<?php function f($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];echo f($a),":",$a[0],":",$r;"#,b"9:9:9");}
#[test]fn byvalue_unlinked(){check(r#"<?php function f($a){$a[0]=9;return $a[0];}$a=[1];$b=[2];$r=&$b[0];echo f($a),":",$a[0],":",$r;"#,b"9:1:2");}
#[test]fn local_two_tables(){check(r#"<?php function f($a){$b=$a;$r=&$b[0];$r=9;return $a[0]*10+$b[0];}$a=[1];$r=&$a[0];unset($r);echo f($a),":",$a[0];"#,b"19:1");}
#[test]fn forward_array(){check(r#"<?php function f($a){return g($a);}function g($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];unset($r);echo f($a),":",$a[0];"#,b"9:1");}
#[test]fn recursive_array(){check(r#"<?php function f($a,$n){if($n===0){return $a[0];}$a[0]++;return f($a,$n-1);}$a=[1];$r=&$a[0];unset($r);echo f($a,5),":",$a[0];"#,b"6:1");}
#[test]fn array_literal_argument(){check(r#"<?php function f($a){$r=&$a[0];$r++;return $a[0];}echo f([3]);"#,b"4");}
#[test]fn mixed_params(){check(r#"<?php function f($a,&$x){$a[0]=9;$x++;return $a[0];}$a=[1];$b=[2];echo f($a,$b[0]),":",$a[0],":",$b[0];"#,b"9:1:3");}
#[test]fn named_array(){check(r#"<?php function f($a,$n=2){$r=&$a[0];$r+=$n;return $r;}$a=[1];echo f(n:4,a:$a),":",$a[0];"#,b"5:1");}
#[test]fn local_release(){check(r#"<?php function f(&$x){$b=[0];$b[0]=&$x;} $a=[1];f($a[0]);$b=$a;$b[0]=9;echo $a[0],":",$b[0];"#,b"1:9");}
#[test]fn append_unset(){check(r#"<?php function f($a){$r=&$a[0];$a[]=7;unset($a[0]);$r++;return $a[1]+$r;}$a=[1];echo f($a),":",$a[0];"#,b"9:1");}
#[test]fn branch_array(){check(r#"<?php function f($a,$flag){if($flag){$a[0]=9;}else{$a[0]=8;}return $a[0];}$a=[1];$r=&$a[0];unset($r);echo f($a,true),":",f($a,false),":",$a[0];"#,b"9:8:1");}
#[test]fn local_gc(){check(r#"<?php function f($n){$a=[7];$r=&$a[0];unset($r);for($i=0;$i<$n;$i++){$b=[1];$r=&$b[0];unset($b,$r);}return $a[0];}echo f(4200);"#,b"7");}
#[test]fn arg_snapshot(){check(r#"<?php function f($a,&$x){$x=9;return $a[0];}$a=[1];echo f($a,$a[0]),":",$a[0];"#,b"1:9");}
#[test]fn arg_snapshot_active(){check(r#"<?php function f($a,&$x){$x=9;return $a[0];}$a=[1];$r=&$a[0];echo f($a,$a[0]),":",$a[0];"#,b"9:9");}
#[test]fn local_two_collapse(){check(r#"<?php function f($a){$a[2]=9;return $a[0]+$a[1]+$a[2];}$a=[1,2,3];$r=&$a[0];$s=&$a[1];unset($r,$s);echo f($a),":",$a[2];"#,b"12:3");}
#[test]fn local_linked_copy(){check(r#"<?php function f($a){$b=$a;$b[1]=9;return $b[0]+$b[1];}$a=[1,2];$r=&$a[0];echo f($a),":",$a[1];"#,b"10:2");}
#[test]fn reject_polymorphic(){assert!(compile(r#"<?php function f($x){return 1;}$a=[1];$r=&$a[0];f($a);f(1);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_root_reference_to_scalar(){assert!(compile(r#"<?php function f(&$x){$x=1;}$a=[1];$r=&$a[0];f($a);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_mixed_array_return(){assert!(compile(r#"<?php function f($a,$flag){if($flag){return $a;}return 1;}$a=[1];$r=&$a[0];f($a,true);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_array_to_scalar(){assert!(compile(r#"<?php function f($a){return $a+1;}$a=[1];$r=&$a[0];f($a);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_scalar_to_array(){assert!(compile(r#"<?php function f($a){return $a[0];}$b=[1];$r=&$b[0];f(1);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_local_nested(){assert!(compile(r#"<?php function f(){$a=[[1]];$r=&$a[0];}f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_local_object(){assert!(compile(r#"<?php function f(){$a=[1];$r=&$a[0];$o=new stdClass();}f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_local_root_type_change(){assert!(compile(r#"<?php function f(){$a=[1];$b=&$a;$r=&$a[0];$b=7;}f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_local_ambiguous_copy(){assert!(compile(r#"<?php function f(){$a=[1];$r=&$a[0];$b=($c=$a);}f();"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_variadic(){assert!(compile(r#"<?php function f(...$a){$r=&$a[0];}f(1);"#.as_bytes(),DEFAULT_LIMITS).is_err());}

// Direct IR bypasses the PHP compiler: the executor must infer the same shape.
fn raw_array_call(conflict:bool)->Result<(Value,Vec<u8>),php_rust_engine::execution::Error>{
    use php_rust_engine::execution::{self,Function,Instruction as I};
    let f=Function{code:vec![I::Const{dst:1,value:Value::Int(0)},I::ArrayGet{dst:2,array:0,key:1},I::Return{src:2}],slots:3,params:1,ref_mask:0};
    let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ArraySet{array:0,key:Some(1),src:1},I::ElementAlias{dst:2,array:0,key:1},I::Clear{slot:2},I::Copy{dst:3,src:0},I::Call{dst:4,function:0,args:vec![3]},I::Clear{slot:3}];
    if conflict{code.extend([I::Copy{dst:3,src:1},I::Call{dst:4,function:0,args:vec![3]},I::Clear{slot:3}]);}
    code.push(I::Return{src:4});
    execution::execute_module(&code,5,&[f],DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous)
}
#[test]fn raw_array_transfer(){assert!(matches!(raw_array_call(false).unwrap().0,Value::Int(0)));}
#[test]fn raw_shape_conflict(){assert_eq!(raw_array_call(true).unwrap_err(),php_rust_engine::execution::Error::InvalidProgram);}
