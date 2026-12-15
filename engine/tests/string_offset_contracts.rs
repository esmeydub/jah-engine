#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(src:&str,m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(src.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn ok(src:&str){for m in MODES{let(v,o)=run(src,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}");assert!(o.is_empty());}}
fn reject(src:&str,e:Error){for m in MODES{assert_eq!(run(src,m).unwrap_err(),e,"{src}");}}
#[test] fn signed_offsets(){ok("<?php $s='abc';return $s[0]==='a' && $s[-1]==='c' && $s[-3]==='a';");}
#[test] fn integer_text(){ok(r#"<?php $s='abc';return $s['01']==='b' && $s['+1']==='b' && $s["\t-2 "]==='b';"#);}
#[test] fn binary_bytes(){ok(r#"<?php $s="\x00\xff\xc3\xa9";return $s[0]==="\x00" && $s[-3]==="\xff" && $s[2]==="\xc3" && $s[3]==="\xa9";"#);}
#[test] fn quiet(){ok("<?php $s='a0';return isset($s[1]) && empty($s[1]) && !isset($s[2]) && empty($s[-3]) && ($s[2]??'x')==='x' && ($s[0]??1/0)==='a';");}
#[test] fn paths(){ok("<?php $o=new stdClass();$o->s=['ab'];$a=$o->s;return $o->s[0][-1]==='b' && $a[0][0][0]==='a' && isset($o->s[0][1]);");}
#[test] fn alias(){ok("<?php $s='abc';$r=&$s;$b=$s;$x=$r[-1];$r='xyz';return $x==='c' && $b[0]==='a' && $r[0]==='x';");}
#[test] fn coalesce_hit(){ok("<?php $a='a';$a[0]??=1;return $a==='a';");ok("<?php $s='a0';$s[-1]??=1/0;return $s==='a0';");}
#[test] fn absent(){reject("<?php $s='a';return $s[1];",Error::MissingStringOffset);reject("<?php $s='';return $s[-1];",Error::MissingStringOffset);ok("<?php $s='a';return !isset($s[-9223372036854775807-1]) && !isset($s[9223372036854775807]);");}
#[test] fn write_now_supported(){ok("<?php $s='a';$s[0]='b';return $s==='b';");}
#[test] fn unsupported(){for s in ["<?php $s='a';return $s[true];","<?php $s='a';return $s['0e0'];","<?php $s='a';return $s['0x'];","<?php $s='a';return isset($s['1.0']);","<?php $s='a';$s[2]??=1;"]{reject(s,Error::UnsupportedOperands);}}
const PRE:&str="<?php $s='a';$k='0';for($i=0;$i<20;$i++){$k.=$k;}";
#[test] fn budget(){ok(&format!("{PRE}for($i=0;$i<63;$i++){{$v=$s[$k];}}return $v==='a';"));reject(&format!("{PRE}for($i=0;$i<64;$i++){{$v=$s[$k];}}return true;"),Error::ResourceLimit);}
#[test] fn shared_budget(){reject(&format!("{PRE}for($i=0;$i<63;$i++){{$v=$s[$k];}}return +$k;"),Error::ResourceLimit);}
#[test] fn across_frames(){let p="<?php function f($s,$k){return $s[$k];}$s='a';$k='0';for($i=0;$i<20;$i++){$k.=$k;}";reject(&format!("{p}for($i=0;$i<64;$i++){{$v=f($s,$k);}}return true;"),Error::ResourceLimit);}
