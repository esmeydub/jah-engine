#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&str,m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn check(s:&str){for m in MODES{let(v,o)=run(s,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{s}");assert!(o.is_empty());}}
fn reject(s:&str,e:Error){for m in MODES{assert_eq!(run(s,m).unwrap_err(),e,"{s}");}}
#[test] fn prefix_integer(){check("<?php return (int)'12px'===12 && (int)'-2.75kg'===-2 && (int)'1e+'===1;");}
#[test] fn prefix_float(){check("<?php return (float)' .125ms'===0.125 && (float)'1e2x'===100.0 && (float)'1e-'===1.0;");}
#[test] fn nonnumeric(){check("<?php return (int)'word'===0 && (float)''===0.0 && (int)'0xff'===0 && (float)'INF'===0.0;");}
#[test] fn binary(){check(r#"<?php return (int)"12\x00x"===12 && (float)"\xff12"===0.0 && (int)"42\xff"===42;"#);}
#[test] fn signed_zero(){for m in MODES{let(v,_)=run("<?php return (float)'-0e+bad';",m).unwrap();assert!(matches!(v,Value::Float(x) if x.to_bits()==(-0.0f64).to_bits()));}}
#[test] fn exact_and_saturated_strings(){check("<?php return (int)'9007199254740993x'===9007199254740993 && (int)'9223372036854775808x'===9223372036854775807 && (int)'-1e20x'===(-9223372036854775807-1) && (int)'1e9999x'===0;");}
#[test] fn native_wrap(){check("<?php return (int)9223372036854775808.0===(-9223372036854775807-1) && (int)18446744073709551616.0===0 && (int)1e20===7766279631452241920 && (int)(-1e20)===-7766279631452241920 && (int)1e300===0;");}
#[test] fn native_nonfinite(){check("<?php return (int)(1e300*1e300)===0 && (int)((-1)**0.5)===0;");}
#[test] fn original_value_and_routes(){check("<?php function f(&$a){return (int)$a;}$s='12x';return f($s)===12 && $s==='12x';");}
#[test] fn implicit_domains_unchanged(){check("<?php return (string)1.5==='1.5';");for s in ["<?php return '12x'+1;","<?php return '12x'%3;","<?php return 1.5%2;"]{reject(s,Error::UnsupportedOperands);}}
#[test] fn accumulated_work(){reject("<?php function f($x){return (float)$x;}$s='1';for($i=0;$i<20;$i++){$s.=$s;}for($i=0;$i<40;$i++){$v=f($s);$w=$s . null;}return 1;",Error::ResourceLimit);}
