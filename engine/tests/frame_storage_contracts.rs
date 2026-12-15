#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
fn run(src:&[u8],mode:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(src,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode)}
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
#[test] fn locals_reset_on_reentry(){for mode in MODES{let (_,out)=run(b"<?php function f($x){if($x){$v=7;}return isset($v)?$v:0;}echo f(1),':',f(0),':',f(1);",mode).unwrap();assert_eq!(out.as_slice(),b"7:0:7");}}
#[test] fn stale_value_cannot_be_read(){for mode in MODES{assert_eq!(run(b"<?php function f($x){if($x){$v=7;}return $v;}f(1);return f(0);",mode).unwrap_err(),Error::UndefinedSlot);}}
#[test] fn byref_owner_released_before_reuse(){for mode in MODES{let (_,out)=run(b"<?php function f(&$x){$x++;}$x=1;$y=10;for($i=0;$i<40;$i++){f($x);f($y);}echo $x,':',$y;",mode).unwrap();assert_eq!(out.as_slice(),b"41:50");}}
#[test] fn returned_array_survives_next_frame(){for mode in MODES{let (_,out)=run(b"<?php function f($x){return [$x,2];}$a=f(1);$b=f(3);$b[0]=9;echo $a[0],':',$b[0];",mode).unwrap();assert_eq!(out.as_slice(),b"1:9");}}
#[test] fn recursion_and_reentry(){for mode in MODES{let (_,out)=run(b"<?php function f($n){if($n===0){return 1;}return $n*f($n-1);}echo f(8),':',f(5);",mode).unwrap();assert_eq!(out.as_slice(),b"40320:120");}}
#[test] fn gc_pressure_does_not_keep_recycled_values(){for mode in MODES{let (_,out)=run(b"<?php function f($i){$o=new stdClass();$o->v=$i;return $o->v;}$s=0;for($i=0;$i<4200;$i++){$s+=f($i);}echo $s;",mode).unwrap();assert_eq!(out.as_slice(),b"8817900");}}
