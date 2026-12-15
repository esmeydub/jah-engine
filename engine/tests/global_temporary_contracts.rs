#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Instruction as I},Value};
fn check(src:&str){let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}: {v:?}");assert!(o.is_empty());}}
#[test]fn short_ternary_consumes_across_branch(){let p=compile(b"<?php $a=([1] ?: [2]);return $a[0]===1;",DEFAULT_LIMITS).unwrap();assert_eq!(p.instructions().iter().filter(|i|matches!(i,I::MoveTemporary{..})).count(),2);assert!(p.instructions().windows(2).any(|w|matches!(w,[I::Clear{..},I::Jump{..}])));check("<?php $a=([1] ?: [2]);return $a[0]===1;");}
#[test]fn empty_branch_releases(){check("<?php $a=([] ?: [2]);$a[0]=3;return $a[0]===3;");}
#[test]fn coalesce_moves(){check("<?php $a=([1] ?? [2]);$a[0]=7;return $a[0]===7;");}
#[test]fn bytes_cross_branch(){check("<?php $s=(('a'.'b') ?: 'c');$s[0]='z';return $s==='zb';");}
#[test]fn literal_crossing_control(){check("<?php $x=true;$a=[$x?[1]:[2],3];$a[0][0]=7;return $a[0][0]===7 && $a[1]===3;");}
#[test]fn nested_match(){check("<?php $a=match([1]){[0]=>[3],[1]=>[4],default=>[5]};return $a[0]===4;");}
#[test]fn match_default(){check("<?php $a=match([9]){[0]=>[3],[1]=>[4],default=>[5]};return $a[0]===5;");}
#[test]fn repeated_dynamic_definition(){check("<?php $s=0;for($i=0;$i<8;$i++){$a=([$i] ?: [99]);$a[0]+=1;$s+=$a[0];}return $s===36;");}
#[test]fn branches_and_continue(){check("<?php $s=0;for($i=0;$i<5;$i++){$a=([$i] ?: [99]);if($i===2){continue;}$s+=$a[0];}return $s===8;");}
#[test]fn alias_and_by_value(){check("<?php $a=[1];$r=&$a;$r=([2] ?: [3]);$b=$r;$b[0]=7;return $a[0]===2 && $b[0]===7;");}
#[test]fn frame_scope(){check("<?php function f($x){return [$x?[1]:[2]];}$a=f(true);$b=f(false);$a[0][0]=7;return $a[0][0]===7 && $b[0][0]===2;");}
#[test]fn call_inside_literal(){check("<?php function f($x){return $x+1;}$a=[true?f(2):f(4),6];return $a[0]===3 && $a[1]===6;");}
#[test]fn object_roots_are_preserved(){check("<?php $o=new stdClass();$a=([$o] ?: []);unset($o);$p=$a[0];$p->x=7;$q=$a[0];return $q->x===7;");}
#[test]fn foreach_and_match(){check("<?php $s=0;foreach([[1],[2]] as $v){$a=match($v){[1]=>[3],default=>[4]};$s+=$a[0];}return $s===7;");}
