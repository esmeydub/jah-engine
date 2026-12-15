#![forbid(unsafe_code)]
use php_rust_engine::{Value,compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error}};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&[u8],m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn int(s:&[u8],want:i64){for m in MODES{assert!(matches!(run(s,m).unwrap().0,Value::Int(n) if n==want),"{s:?}");}}
#[test] fn prefix_postfix(){int(b"<?php $a=[3];$b=$a[0]++;return $b*10+$a[0];",34);int(b"<?php $a=[3];$b=--$a[0];return $b*10+$a[0];",22);}
#[test] fn nested_cow(){int(b"<?php $a=[[1]];$b=$a;$x=$a[0][0]++;return $x*100+$a[0][0]*10+$b[0][0];",121);}
#[test] fn property_alias(){int(b"<?php $o=new stdClass();$o->v=3;$r=&$o->v;$x=$o->v++;return $r*10+$x;",43);int(b"<?php $o=new stdClass();$o->v=[3];$r=&$o->v;$x=++$o->v[0];return $r[0]*10+$x;",44);}
#[test] fn root_alias(){int(b"<?php $a=[3];$r=&$a;$x=--$r[0];return $a[0]*10+$x;",22);}
#[test] fn strings(){for m in MODES{let(v,o)=run(b"<?php $a=['Z9'];$b=$a;$x=$a[0]++;echo $a[0],$b[0];return $x;",m).unwrap();assert_eq!(o,b"AA0Z9");assert!(matches!(v,Value::Bytes(s) if s.as_bytes()==b"Z9"));}}
#[test] fn key_once(){int(b"<?php function f(&$i){$i++;return 0;}$i=0;$a=[3];$x=$a[f($i)]++;return $i*100+$x*10+$a[0];",134);int(b"<?php $a=[[1,2],[3,4]];$i=0;$x=$a[$i][$i++]++;return $x*100+$a[1][0]*10+$i;",341);}
#[test] fn statements_and_control(){int(b"<?php $a=[0];++$a[0];for($i=0;$i<3;$i++,$a[0]++){}$a[0]--;return $a[0];",3);int(b"<?php $o=new stdClass();$o->v=0;$b=false && ++$o->v;return $o->v;",0);}
#[test] fn missing_is_not_quiet(){for m in MODES{assert_eq!(run(b"<?php $a=[];return $a[0]++ ?? 3;",m).unwrap_err(),Error::MissingArrayKey);assert_eq!(run(b"<?php $o=new stdClass();return ++$o->v;",m).unwrap_err(),Error::MissingProperty);}}
#[test] fn unsupported_paths(){for s in [b"<?php $a=[1];return $a[]++;".as_slice(),b"<?php $o=new stdClass();return ++$o->v->x;",b"<?php $a=[1];return ++$a[0]++;",b"<?php $a=[1];return isset($a[0]++);",b"<?php return [1][0]++;"]{assert!(compile(s,DEFAULT_LIMITS).is_err(),"{s:?}");}}
#[test] fn shared_budget(){let src=format!("<?php function f($s){{$a=[$s];return $a[0]++;}}$s='{}';for($i=0;$i<2048;$i++){{$b=f($s);}}","a".repeat(32768));for m in MODES{assert_eq!(run(src.as_bytes(),m).unwrap_err(),Error::ResourceLimit);}}
