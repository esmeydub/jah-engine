#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::ArrayMode,Value};
fn ok(src:&str){let p=compile(src.as_bytes(),DEFAULT_LIMITS).unwrap();for m in [ArrayMode::Contiguous,ArrayMode::Segmented]{let(v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}: {v:?}");assert!(o.is_empty());}}
#[test] fn and_assign(){ok(r#"<?php $a=true and false;return $a===true;"#);}
#[test] fn and_skip(){ok(r#"<?php $a=0;false and ($a=3);return $a===0;"#);}
#[test] fn or_rhs(){ok(r#"<?php $a=0;false or $a=3;return $a===3;"#);}
#[test] fn xor_live(){ok(r#"<?php $a=false;$r=($a xor ($a=true));return $r===false && $a===true;"#);}
#[test] fn word_for(){ok(r#"<?php $s=0;for($i=0 or false;$i<3;$i++ and true){$s+=$i;}return $s===3;"#);}
#[test]
fn for_expression_lists_preserve_order_and_original_array() {
    let source = br#"<?php
        function mark($tag) { print $tag; return false; }
        $original = [1, 2];
        $copy = $original;
        for (mark("i"), $i = 0; mark("t"), $missing, $copy[0], $i < 3; $i++ + 1, mark("u")) {
            if ($i === 1) { continue; }
            ($copy[0] = $i + 5);
            print "b";
        }
        echo $original[0], "|", $copy[0], "|", $i;
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"itbututbut1|7|3");
    }
}
#[test] fn word_array(){ok(r#"<?php $a=[0];$a[0]=1 or ($a[0]=2);return $a===[1];"#);}
#[test] fn assign_tight(){ok(r#"<?php $a=1;$b=0;$r=$a+$b=3;return $r===4 && $b===3;"#);}
#[test] fn assign_ternary_rhs(){ok(r#"<?php $a=0;$r=false?1:$a=2;return $r===2 && $a===2;"#);}
#[test] fn short_chain(){ok(r#"<?php $a=0;$r=$a?:0?:3;return $r===3;"#);}
#[test] fn switch_fall(){ok(r#"<?php $x=0;switch(1){case 1:$x+=1;case 2:$x+=2;default:$x+=4;}return $x===7;"#);}
#[test] fn switch_default_mid_miss(){ok(r#"<?php $x=0;switch(4){case 1:$x=1;break;default:$x=2;case 3:$x+=3;break;}return $x===5;"#);}
#[test] fn switch_default_mid_hit(){ok(r#"<?php $x=0;switch(3){case 1:$x=1;break;default:$x=2;case 3:$x+=3;break;}return $x===3;"#);}
#[test] fn switch_live(){ok(r#"<?php $a=1;$x=0;switch($a){case ($a=2):$x=1;break;case 1:$x=2;break;}return $a===2 && $x===1;"#);}
#[test] fn switch_temp(){ok(r#"<?php $a=1;$x=0;switch($a+0){case ($a=2):$x=1;break;case 1:$x=2;break;}return $a===2 && $x===2;"#);}
#[test] fn switch_lazy_case(){ok(r#"<?php $x=0;switch(1){case 1:$x=1;case 1/0:$x+=2;break;}return $x===3;"#);}
#[test] fn switch_continue_two(){ok(r#"<?php $x=0;for($i=0;$i<3;$i++){switch($i+0){case 1:continue 2;default:$x++;}$x+=10;}return $x===22;"#);}
#[test] fn switch_foreach_break(){ok(r#"<?php $x=0;switch(1+0){case 1:foreach([1,2] as $v){$x+=$v;break 2;}$x=99;}return $x===1;"#);}
#[test] fn switch_foreach_continue(){ok(r#"<?php $x=0;foreach([1,2,3] as $v){switch($v+0){case 2:continue 2;default:$x+=$v;}}return $x===4;"#);}
#[test] fn switch_return(){ok(r#"<?php function f($x){switch($x){case 2:return 7;default:return 8;}}return f(2)===7 && f(3)===8;"#);}
#[test] fn reject_full_chain(){assert!(compile(r#"<?php return true?1:2?3:4;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_mixed_chain1(){assert!(compile(r#"<?php return true?1:2?:4;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_mixed_chain2(){assert!(compile(r#"<?php return true?:2?3:4;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_duplicate_default(){assert!(compile(r#"<?php switch(1){default:break;default:break;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_continue_switch(){assert!(compile(r#"<?php switch(1){case 1:continue;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_continue_outer_switch(){assert!(compile(r#"<?php switch(1){case 1:while(true){continue 2;}}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_bad_label(){assert!(compile(r#"<?php switch(1){echo 1;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_bad_case(){assert!(compile(r#"<?php switch(1){case :break;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_bad_level(){assert!(compile(r#"<?php switch(1){case 1:break 2;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_unterminated(){assert!(compile(r#"<?php switch(1){case 1:break;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_mixed_alternative_syntax(){assert!(compile(r#"<?php switch(1):case 1:break;}"#.as_bytes(),DEFAULT_LIMITS).is_err());}
#[test] fn reject_word_missing_rhs(){assert!(compile(r#"<?php return true and;"#.as_bytes(),DEFAULT_LIMITS).is_err());}
