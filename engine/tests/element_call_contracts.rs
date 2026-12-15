#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{self,ArrayMode,Error,Function,Instruction as I},Value};
fn check(src:&str,wanted:&[u8]){
    let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{
        let (v,out)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(1)));assert_eq!(out.as_slice(),wanted);
    }
}
#[test] fn direct(){check(r#"<?php function f(&$x){$x+=10;}$a=[50,100];f($a[0]);echo $a[0];"#,b"60");}
#[test] fn after_return_single(){check(r#"<?php function f(&$x){$x=11;}$a=[10];f($a[0]);$b=$a;$b[0]=20;echo $a[0],":",$b[0];"#,b"11:20");}
#[test] fn after_return_active(){check(r#"<?php function f(&$x){$x=11;}$a=[10];$r=&$a[0];f($a[0]);$b=$a;$b[0]=20;echo $a[0],":",$b[0],":",$r;"#,b"20:20:20");}
#[test] fn shared_before_binding(){check(r#"<?php function f(&$x){$x=9;}$a=[1];$b=$a;f($b[0]);echo $a[0],":",$b[0];"#,b"1:9");}
#[test] fn same_element(){check(r#"<?php function f(&$x,&$y){$x=5;$y+=3;}$a=[1];f($a[0],$a[0]);echo $a[0];"#,b"8");}
#[test] fn distinct_elements(){check(r#"<?php function f(&$x,&$y){$x=7;$y=8;}$a=[1,2];f($a[0],$a[1]);echo $a[0],":",$a[1];"#,b"7:8");}
#[test] fn byvalue_snapshot(){check(r#"<?php function f($v,&$x){$x=7;return $v;}$a=[1];$v=f($a[0],$a[0]);echo $v,":",$a[0];"#,b"1:7");}
#[test] fn named_order(){check(r#"<?php function f(&$x,$v=2){$x+=$v;}$a=[1];f(v:5,x:$a[0]);echo $a[0];"#,b"6");}
#[test] fn default_value(){check(r#"<?php function f(&$x,$v=2){$x+=$v;}$a=[1];f($a[0]);echo $a[0];"#,b"3");}
#[test] fn forward_recursive(){check(r#"<?php function f(&$x,$n){if($n>0){$x++;f($x,$n-1);}}$a=[1];f($a[0],12);echo $a[0];"#,b"13");}
#[test] fn mutual_recursion(){check(r#"<?php function f(&$x,$n){if($n>0){$x++;g($x,$n-1);}}function g(&$x,$n){f($x,$n);}$a=[1];f($a[0],6);echo $a[0];"#,b"7");}
#[test] fn rebind_local(){check(r#"<?php function f(&$x){$y=9;$x=&$y;$x++;}$a=[1];f($a[0]);$b=$a;$b[0]=8;echo $a[0],":",$b[0];"#,b"1:8");}
#[test] fn unset_local(){check(r#"<?php function f(&$x){unset($x);$x=9;}$a=[1];f($a[0]);$b=$a;$b[0]=8;echo $a[0],":",$b[0];"#,b"1:8");}
#[test] fn return_snapshot(){check(r#"<?php function f(&$x){$x=7;return $x;}$a=[1];$v=f($a[0]);$v=8;echo $a[0],":",$v;"#,b"7:8");}
#[test] fn binary(){check(r#"<?php function f(&$x,$s){$x.=$s;return $x;}$a=["ab"];echo f($a[0],"cd"),":",$a[0];"#,b"abcd:abcd");}
#[test] fn missing_key(){check(r#"<?php function f(&$x){if($x===null){$x=9;}}$a=[];f($a[3]);echo count($a),":",$a[3];"#,b"1:9");}
#[test] fn key_string(){check(r#"<?php function f(&$x){$x++;}$a=["key"=>1];f($a["key"]);echo $a["key"];"#,b"2");}
#[test] fn nested_argument(){check(r#"<?php function f(&$x,$v){$x+=$v;}function g(&$x){$x=8;return 2;}$a=[1];f($a[0],g($a[0]));echo $a[0];"#,b"10");}
#[test] fn conditional(){check(r#"<?php function f(&$x){$x++;}$a=[1,2];for($i=0;$i<10;$i++){if($i%2===0){f($a[0]);}else{f($a[1]);}}echo $a[0],":",$a[1];"#,b"6:7");}
#[test] fn gc_pressure(){check(r#"<?php function f(&$x){$y=1;$z=&$y;$x++;}$a=[1];for($i=0;$i<4200;$i++){f($a[0]);}echo $a[0];"#,b"4201");}
#[test] fn locals_reset(){check(r#"<?php function f(&$x,$flag){if($flag){$local=7;}$x+=isset($local)?7:1;}$a=[1];f($a[0],true);f($a[0],false);echo $a[0];"#,b"9");}
#[test] fn alias_param(){check(r#"<?php function f(&$x){$x++;}$a=[1];$r=&$a[0];f($r);echo $a[0],":",$r;"#,b"2:2");}
#[test] fn copy_distant(){check(r#"<?php function f(&$x){$x++;}$a=[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];f($a[0]);$b=$a;$b[256]=9;$r=&$a[0];$r=7;echo $a[0],":",$b[0],":",$b[256];"#,b"7:1:9");}
#[test] fn no_call(){check(r#"<?php function f(){return 1;}$a=[1];$r=&$a[0];echo $r;"#,b"1");}
#[test] fn reject_array_argument(){assert!(compile(r#"<?php function f($x){return 1;}$a=[1];$r=&$a[0];f($a);f(1);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_root_reference_to_scalar(){assert!(compile(r#"<?php function f(&$x){$x=1;}$a=[1];$r=&$a[0];f($a);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_nested_array_return(){assert!(compile(r#"<?php function f(&$x){return [[1]];}$a=[1];f($a[0]);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_array_local(){assert!(compile(r#"<?php function f(&$x){$a=[[1]];$x=&$a[0];}$a=[1];f($a[0]);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_object_local(){assert!(compile(r#"<?php function f(&$x){$o=new stdClass();}$a=[1];f($a[0]);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test]fn reject_foreach_now_admitted(){check(r#"<?php function f(&$x){$x++;}$a=[1];f($a[0]);foreach($a as $v){echo $v;}"#,b"2");}
#[test]fn reject_foreach_active_call(){assert!(compile(r#"<?php function f(&$x){$x++;}$a=[1];f($a[0]);foreach($a as $v){f($v);}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_array_nested(){assert!(compile(r#"<?php function f(&$x){$x++;}$a=[[1]];f($a[0]);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_array_ref_payload(){assert!(compile(r#"<?php function f(&$x){$x=[1];}$a=[1];f($a[0]);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_variadic(){assert!(compile(r#"<?php function f(&$x,...$v){$x++;}$a=[1];f($a[0],2);"#.as_bytes(),DEFAULT_LIMITS).is_err());}
fn raw_call(clear:bool,duplicate:bool)->Result<(Value,Vec<u8>),Error>{
    let f=Function{code:vec![I::Return{src:0}],slots:if duplicate{2}else{1},params:if duplicate{2}else{1},ref_mask:if duplicate{3}else{1}};
    let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Int(0)},I::ArraySet{array:0,key:Some(1),src:1},I::ElementAlias{dst:2,array:0,key:1},I::Call{dst:3,function:0,args:if duplicate{vec![2,2]}else{vec![2]}}];
    if clear{code.push(I::Clear{slot:2});if duplicate{code.push(I::Clear{slot:2});}}
    code.push(I::Return{src:3});
    execution::execute_module(&code,4,&[f],DEFAULT_LIMITS,OUTPUT_LIMIT,ArrayMode::Contiguous)
}
#[test]fn raw_transfer_ok(){assert!(matches!(raw_call(true,false).unwrap().0,Value::Int(0)));}
#[test]fn raw_reject_missing_cleanup(){assert_eq!(raw_call(false,false).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_reject_duplicate_owner(){assert_eq!(raw_call(true,true).unwrap_err(),Error::InvalidProgram);}
