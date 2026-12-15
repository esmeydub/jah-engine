#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
const PRE:&str="<?php $s='x';for($i=0;$i<20;$i++){$s.=$s;}";
fn run(src:&str,m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(src.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn ok(src:&str){for m in MODES{let(v,o)=run(src,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}");assert!(o.is_empty());}}
fn reject(src:&str){for m in MODES{assert_eq!(run(src,m).unwrap_err(),Error::ResourceLimit,"{src}");}}
#[test] fn strict_boundary(){ok(&format!("{PRE}for($i=0;$i<63;$i++){{$v=$s===$s;}}return $v;"));reject(&format!("{PRE}for($i=0;$i<64;$i++){{$v=$s===$s;}}return $v;"));}
#[test] fn loose_boundary(){ok(&format!("{PRE}for($i=0;$i<31;$i++){{$v=$s==$s;}}return $v;"));reject(&format!("{PRE}for($i=0;$i<32;$i++){{$v=$s==$s;}}return $v;"));}
#[test] fn cross_frame(){let p="<?php function f($x){return $x=== $x;}$s='x';for($i=0;$i<20;$i++){$s.=$s;}";ok(&format!("{p}for($i=0;$i<63;$i++){{$v=f($s);}}return $v;"));reject(&format!("{p}for($i=0;$i<64;$i++){{$v=f($s);}}return $v;"));}
#[test] fn structural_shared(){let p=format!("{PRE}$a=[$s];$b=[$s];for($i=0;$i<31;$i++){{$v=$s==$s;}}");ok(&format!("{p}return $a===$b;"));reject(&format!("{p}$v=$a===$b;return $a===$b;"));}
#[test] fn object_shared(){reject(&format!("{PRE}$a=new stdClass();$b=new stdClass();$a->x=$s;$b->x=$s;for($i=0;$i<31;$i++){{$v=$s==$s;}}return $a==$b;"));}
#[test] fn scalar_mixed(){let p=format!("{PRE}for($i=0;$i<63;$i++){{$v=$s>1;}}");ok(&format!("{p}return $v;"));reject(&format!("{p}return 1.5<$s;"));}
#[test] fn lazy_and_constant_time(){ok(&format!("{PRE}for($i=0;$i<100;$i++){{$a=$s==true;$b=$s!==1;$c=false && ($s==$s);}}return $a && $b && !$c;"));}
#[test] fn match_charges(){reject(&format!("{PRE}for($i=0;$i<64;$i++){{$v=match($s){{$s=>true,default=>false}};}}return $v;"));}
#[test] fn shared_storage_semantics(){ok("<?php $a='1e9999';$b=$a;$c=$a . null;return $a==$b && $a===$c && ($b<=>$c)===0;");ok("<?php $a='01';$b=$a;$b.='x';return $a!==$b && $a!=$b && $a==1;");}
