#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
const PRE:&str="<?php $s='0';for($i=0;$i<20;$i++){$s.=$s;}";
fn run(src:&str,m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(src.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn ok(src:&str){for m in MODES{let(v,o)=run(src,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}");assert!(o.is_empty());}}
fn reject(src:&str){for m in MODES{assert_eq!(run(src,m).unwrap_err(),Error::ResourceLimit,"{src}");}}
#[test] fn unary_boundary(){ok(&format!("{PRE}for($i=0;$i<63;$i++){{$v=+$s;}}return $v===0;"));reject(&format!("{PRE}for($i=0;$i<64;$i++){{$v=+$s;}}return true;"));}
#[test] fn binary_boundary(){ok(&format!("{PRE}for($i=0;$i<31;$i++){{$v=$s+$s;}}return $v===0;"));reject(&format!("{PRE}for($i=0;$i<32;$i++){{$v=$s+$s;}}return true;"));}
#[test] fn complement_boundary(){ok(&format!("{PRE}for($i=0;$i<63;$i++){{$v= ~$s;}}return (bool)$v;"));reject(&format!("{PRE}for($i=0;$i<64;$i++){{$v= ~$s;}}return true;"));}
#[test] fn pair_boundary(){ok(&format!("{PRE}for($i=0;$i<31;$i++){{$v=$s|$s;}}return $v===$s;"));reject(&format!("{PRE}for($i=0;$i<32;$i++){{$v=$s^$s;}}return true;"));}
#[test] fn shared_domains(){let p=format!("{PRE}for($i=0;$i<31;$i++){{$v=$s+$s;}}$v= ~$s;");ok(&format!("{p}return (bool)$v;"));reject(&format!("{p}return $s%3;"));}
#[test] fn across_frames(){let p="<?php function f($s){return $s+1;}$s='0';for($i=0;$i<20;$i++){$s.=$s;}";ok(&format!("{p}for($i=0;$i<63;$i++){{$v=f($s);}}return $v===1;"));reject(&format!("{p}for($i=0;$i<64;$i++){{$v=f($s);}}return true;"));}
#[test] fn other_budgets_independent(){ok(&format!("{PRE}for($i=0;$i<63;$i++){{$v=+$s;}}return $v===0 && $s===$s && (int)$s===0;"));}
#[test] fn lazy_and_numeric(){ok(&format!("{PRE}for($i=0;$i<100;$i++){{$v=false && ($s+$s);$a=2**3;$b=1<<2;}}return !$v && $a===8 && $b===4;"));}
