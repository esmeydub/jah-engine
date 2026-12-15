#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error,Instruction as I,execute},Value};
fn ok(src:&str){let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();for m in [ArrayMode::Contiguous,ArrayMode::Segmented]{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}: {v:?}");assert!(o.is_empty());}}
#[test] fn chain(){ok(r#"<?php $a=$b=10;return $a===10 && $b===10;"#);}
#[test] fn snapshot(){ok(r#"<?php $a=0;$v=($a=2)+($a=3);return $v===5 && $a===3;"#);}
#[test] fn alias(){ok(r#"<?php $a=1;$r=&$a;$v=($r+=3);$r=5;return $v===4 && $a===5;"#);}
#[test] fn array_cow(){ok(r#"<?php $a=[1];$b=$a;$r=($b[0]=[2]);$b[0][0]=3;return $a===[1] && $r===[2] && $b===[[3]];"#);}
#[test] fn byte_int(){ok(r#"<?php $s="abc";$r=($s[1]=7);return $r==="7" && $s==="a7c";"#);}
#[test] fn byte_property_alias(){ok(r#"<?php $o=new stdClass();$s="ab";$o->s=&$s;$r=($o->s[0]=7);return $r==="7" && $s==="7b";"#);}
#[test] fn coalesce_false(){ok(r#"<?php $a=false;$r=($a??=1/0);return $r===false && $a===false;"#);}
#[test] fn coalesce_array(){ok(r#"<?php $a=[];$r=($a[0][1]??=4);return $r===4 && $a[0][1]===4;"#);}
#[test] fn coalesce_string_hit(){ok(r#"<?php $s="ab";$r=($s[-1]??=1/0);return $r==="b" && $s==="ab";"#);}
#[test] fn compound_path(){ok(r#"<?php $a=[[2]];$r=($a[0][0]*=3);return $r===6 && $a[0][0]===6;"#);}
#[test] fn computed_key_once(){ok(r#"<?php function k(&$n){$n++;return 0;}$n=0;$a=[2];$r=($a[k($n)]*=3);return $n===1 && $r===6 && $a[0]===6;"#);}
#[test] fn key_live(){ok(r#"<?php $a=[1,2];$i=0;$r=($a[$i]+=($i=1));return $r===3 && $a===[1,3];"#);}
#[test] fn argument(){ok(r#"<?php function f($x,$y){return $x*10+$y;}$a=0;$r=f(($a=2),($a=3));return $r===23 && $a===3;"#);}
#[test] fn short_circuit(){ok(r#"<?php $a=0;$r=false&&($a=8);$v=true||($a=9);return $a===0 && $r===false && $v===true;"#);}
#[test] fn invalid_result_slot_even_unreachable(){let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::DimensionAssign{root:0,property:None,parents:vec![],key:0,src:0,result:Some(9)}];assert_eq!(execute(&code,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
#[test] fn result_cannot_alias_input_register(){let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::DimensionAssign{root:0,property:None,parents:vec![],key:0,src:0,result:Some(0)}];assert_eq!(execute(&code,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
