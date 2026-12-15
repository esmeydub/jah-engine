#![forbid(unsafe_code)]
use php_rust_engine::{Value,compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error}};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&[u8],m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn integer(s:&[u8],expected:i64){for m in MODES{assert!(matches!(run(s,m).unwrap().0,Value::Int(x) if x==expected),"{s:?}");}}
#[test] fn prefix_postfix(){integer(b"<?php $a=3;return $a++;",3);integer(b"<?php $a=3;return ++$a;",4);integer(b"<?php $a=3;return $a--;",3);integer(b"<?php $a=3;return --$a;",2);}
#[test] fn snapshots(){integer(b"<?php $a=1;return ++$a + ++$a;",5);integer(b"<?php $a=1;return $a++ + $a++;",3);integer(b"<?php $a=1;return ++$a + $a++;",4);}
#[test] fn precedence(){integer(b"<?php $a=2;return $a++**2;",4);integer(b"<?php $a=2;return ++$a**2;",9);integer(b"<?php $a=2;return -++$a;",-3);}
#[test] fn original_string_type(){for m in MODES{assert!(matches!(run(b"<?php $a='002';return $a++;",m).unwrap().0,Value::Bytes(s) if s.as_bytes()==b"002"));assert!(matches!(run(b"<?php $a='002';return ++$a;",m).unwrap().0,Value::Int(3)));}}
#[test] fn original_float_bits(){for m in MODES{assert!(matches!(run(b"<?php $a=-0.0;return $a++;",m).unwrap().0,Value::Float(x) if x.to_bits()==(-0.0f64).to_bits()));assert!(matches!(run(b"<?php $a=9223372036854775807;return ++$a;",m).unwrap().0,Value::Float(x) if x==9223372036854775808.0));}}
#[test] fn null_and_lazy(){for m in MODES{assert!(matches!(run(b"<?php $a=null;return $a++;",m).unwrap().0,Value::Null));}integer(b"<?php $a=null;$b=$a++ ?? 3;return $a+$b;",4);integer(b"<?php $a=1;$b=false && ++$a;return $a;",1);}
#[test] fn alias_and_cow(){for m in MODES{let(v,o)=run(b"<?php $a='Z9';$r=&$a;$b=$r++;echo $a;return $b;",m).unwrap();assert_eq!(o,b"AA0");assert!(matches!(v,Value::Bytes(s) if s.as_bytes()==b"Z9"));}integer(b"<?php $a=3;$r=&$a;$a=$r++;return $r;",3);}
#[test] fn function_and_control(){integer(b"<?php function f(&$a){return $a++;}$a=3;$b=f($a);return $a+$b;",7);integer(b"<?php $i=0;$s=0;while($i++<3){$s+=$i;}return $s;",6);}
#[test] fn unsupported_targets(){for s in [b"<?php return ++1;".as_slice(),b"<?php $a=1;return ++$a++;",b"<?php $a=[1];return ++$a[];",b"<?php $a=[1];return $a[]++;",b"<?php $o=new stdClass();$o->v=1;return ++$o->v->x;",b"<?php $a=1;return isset($a++);",b"<?php function f(&$a){}$a=1;f($a++);"]{assert!(compile(s,DEFAULT_LIMITS).is_err(),"{s:?}");}}
#[test] fn budget_shared_across_frames(){let src=format!("<?php function f($a){{return $a++;}}$s='{}';for($i=0;$i<2048;$i++){{$b=f($s);}}", "a".repeat(32768));for m in MODES{assert_eq!(run(src.as_bytes(),m).unwrap_err(),Error::ResourceLimit);}}
