#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT}, execution::{execute,ArrayMode,Error,Instruction as I},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn check(src:&str){let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES {let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}: {v:?}");assert!(o.is_empty());}}
fn moves(src:&str)->usize{compile(src.as_bytes(),DEFAULT_LIMITS).unwrap().instructions().iter().filter(|i|matches!(i,I::MoveTemporary{..})).count()}
#[test] fn literal_moves(){assert_eq!(moves("<?php $a=[1,2];return count($a)===2;"),1);check("<?php $a=[1,2];$a[0]=9;return $a[0]===9;");}
#[test] fn bytes_moves(){assert_eq!(moves("<?php $s='a'.'b';return $s==='ab';"),1);check("<?php $s='a'.'b';$s[0]='z';return $s==='zb';");}
#[test] fn cast_moves(){assert_eq!(moves("<?php $s=(string)123;return $s==='123';"),1);check("<?php $s=(string)123;$s[1]='x';return $s==='1x3';");}
#[test] fn named_variables_are_not_consumed(){assert_eq!(moves("<?php $a=[1];$b=$a;return $a===$b;"),1);check("<?php $a=[1];$b=$a;$b[0]=9;return $a[0]===1 && $b[0]===9;");}
#[test] fn nested_clear(){let p=compile(b"<?php $a=[[1],[2]];return count($a)===2;",DEFAULT_LIMITS).unwrap();let code=p.instructions();assert!(code.windows(2).any(|w|matches!(w,[I::ArraySet{src,..},I::Clear{slot}] if src==slot)));check("<?php $a=[[1],[2]];$a[0][0]=9;return $a[0][0]===9 && $a[1][0]===2;");}
#[test] fn aliases_and_bindings(){check("<?php $a=[1];$r=&$a;$r=[2,3];$b=$r;$r[0]=8;return $a[0]===8 && $b[0]===2;");}
#[test] fn protected_branch(){check("<?php $a=[];$b=$a ?: [4];return count($a)===0 && $b[0]===4;");check("<?php $a=([1] ?: [2]);return $a[0]===1;");}
#[test] fn multiple_definitions(){check("<?php $a=true?[1]:[2];$b=false?[3]:[4];return $a[0]===1 && $b[0]===4;");}
#[test] fn loops_and_jumps(){check("<?php $i=0;$n=0;while($i<5){$i++;$a=[[$i]];if($i===2){continue;}$n+=$a[0][0];if($i===4){break;}}return $n===8;");}
#[test] fn foreach_snapshot(){check("<?php $s=0;foreach([[1],[2],[3]] as $a){$s+=$a[0];$a[0]=9;}return $s===6;");}
#[test] fn calls_and_frames(){check("<?php function f(&$x){$x=[[2]];return $x;} $a=[1];$b=f($a);$b[0][0]=7;return $a[0][0]===2 && $b[0][0]===7;");}
#[test] fn property_and_arrays(){check("<?php $o=new stdClass();$o->a=[[1]];$b=$o->a;$o->a[0][0]=8;return $b[0][0]===1 && $o->a[0][0]===8;");}
#[test] fn control_target_relocation(){check("<?php $x=0;if(false){$x=count([[1]]);}else{$x=count([[2],[3]]);}return $x===2;");}
#[test] fn raw_move_consumes(){let code=[I::ArrayNew{dst:0},I::MoveTemporary{dst:1,src:0},I::Return{src:0}];assert_eq!(execute(&code,2,DEFAULT_LIMITS).unwrap_err(),Error::UndefinedSlot);let code=[I::ArrayNew{dst:0},I::MoveTemporary{dst:1,src:0},I::Return{src:1}];assert!(matches!(execute(&code,2,DEFAULT_LIMITS).unwrap(),Value::Array(a) if a.is_empty()));}
#[test] fn raw_move_invalid(){let code=[I::Const{dst:0,value:Value::Int(1)},I::MoveTemporary{dst:1,src:0},I::Return{src:1}];assert_eq!(execute(&code,2,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);let code=[I::ArrayNew{dst:0},I::BindAlias{dst:1,src:0},I::MoveTemporary{dst:2,src:0},I::Return{src:2}];assert_eq!(execute(&code,3,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test] fn raw_move_validates_unreachable(){let code=[I::Const{dst:0,value:Value::Null},I::Return{src:0},I::MoveTemporary{dst:0,src:0}];assert_eq!(execute(&code,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);let code=[I::Const{dst:0,value:Value::Null},I::Return{src:0},I::MoveTemporary{dst:1,src:0}];assert_eq!(execute(&code,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
#[test] fn numeric_no_new_moves(){assert_eq!(moves("<?php $i=0;while($i<10){$i++;}return $i;"),0);}
