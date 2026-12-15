#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
fn check(src:&[u8],expected:i64,output:&[u8]){
    let p=compile(src,DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{
        let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(n) if n==expected),"{v:?}");assert_eq!(o,output);
    }
}
#[test] fn numeric_updates(){check(b"<?php $a=12;$a+=3;$a-=5;$a*=4;$a/=2;$a%=7;return $a;",6,b"");}
#[test] fn increment_statements(){check(b"<?php $a=10;++$a;$a++;--$a;$a--;return $a;",10,b"");}
#[test] fn aliases_and_calls(){check(b"<?php function f(&$x){$x+=2;return 3;}$a=4;$b=&$a;$b+=f($a);return $a;",9,b"");}
#[test] fn concat_binary(){check(b"<?php $s='a';$s.='b';echo $s;return 2;",2,b"ab");}
#[test] fn for_lists(){check(b"<?php $s=0;for($i=0,$j=10;$i<5;++$i,$j-=2){if($i===2){continue;}$s+=$j;}return $s;",24,b"");}
#[test] fn do_while_continue(){check(b"<?php $i=0;$s=0;do{$i++;if($i===2){continue;}$s+=$i;}while($i<4);return $s;",8,b"");}
#[test] fn do_break_and_once(){check(b"<?php $i=0;do{$i++;}while(false);do{$i++;break;}while(1/0);return $i;",2,b"");}
#[test] fn elseif_chain(){check(b"<?php $i=3;if(false){return 1;}elseif($i===3){echo 'ok';}else if(1/0){return 2;}else{return 4;}return 9;",9,b"ok");}
#[test] fn nested_control(){check(b"<?php $s=0;for($i=0;$i<3;$i++){ $j=0;do{$j++;if($j===1){continue;}if($j===3){break;}$s++;}while($j<5);}return $s;",3,b"");}
#[test] fn numeric_overflow(){let p=compile(b"<?php $a=9223372036854775807;$a++;return $a;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x43e0000000000000));}
#[test] fn rejected_syntax_and_types(){for s in [b"<?php $a=0;return $a++++;".as_slice(),b"<?php $a=[1];$a[]++;",b"<?php $a=0;for($a=1,;;){}",b"<?php do{}while(false)",b"<?php if(false){}elseif(true){@;}"]{assert!(compile(s,DEFAULT_LIMITS).is_err(),"{s:?}");}let p=compile(b"<?php $a='foo!';$a++;",DEFAULT_LIMITS).unwrap();assert_eq!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap_err(),Error::UnsupportedOperands);}
#[test] fn fuel_and_errors(){let mut l=DEFAULT_LIMITS;l.steps=25;let p=compile(b"<?php do{}while(true);",l).unwrap();assert_eq!(p.run(l,10).unwrap_err(),Error::StepLimit);let p=compile(b"<?php $x=2;$x/=0;",l).unwrap();assert_eq!(p.run(l,10).unwrap_err(),Error::DivisionByZero);}
