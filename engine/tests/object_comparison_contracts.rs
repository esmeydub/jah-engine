#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(s:&str,m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn check(s:&str){for m in MODES{let(v,o)=run(s,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{s}");assert!(o.is_empty());}}
fn reject(s:&str,e:Error){for m in MODES{assert_eq!(run(s,m).unwrap_err(),e,"{s}");}}
#[test] fn identity_and_structure(){check("<?php $a=new stdClass();$b=new stdClass();$a->x=1;$b->x='01';return $a==$b && $a!==$b;");}
#[test] fn unordered_fields(){check("<?php $a=new stdClass();$b=new stdClass();$a->x=1;$a->y=2;$b->y=2;$b->x=1;return $a==$b && $a<=$b && $a>=$b;");}
#[test] fn directional_missing(){check("<?php $a=new stdClass();$b=new stdClass();$a->x=1;$b->y=1;return ($a<=>$b)===1 && ($b<=>$a)===1 && !($a<$b) && !($a>$b);");}
#[test] fn directional_order(){check("<?php $a=new stdClass();$b=new stdClass();$a->x=1;$a->y=2;$b->y=1;$b->x=2;return $a<$b && $a>$b;");}
#[test] fn cardinality(){check("<?php $a=new stdClass();$b=new stdClass();$a->x=99;$b->x=1;$b->y=2;return $a<$b;");}
#[test] fn mixed_domains(){check("<?php $a=new stdClass();return $a==true && $a!=false && $a!=null && $a>[] && $a>'1';");}
#[test] fn nested_graph(){check("<?php $a=new stdClass();$b=new stdClass();$c=new stdClass();$d=new stdClass();$c->x=1;$d->x='1';$a->x=[$c];$b->x=[$d];return $a==$b && [$a]==[$b] && [$a]!==[$b];");}
#[test] fn alias_and_mutation(){check("<?php $a=new stdClass();$b=new stdClass();$a->x=1;$b->x=1;$r=&$a->x;$old=$a==$b;$r=2;return $old && $a>$b;");}
#[test] fn same_identity_cycle_and_nan(){check("<?php $a=new stdClass();$a->x=$a;$a->n=(-1)**0.5;$b=$a;return $a==$b && $a===$b;");check("<?php $a=new stdClass();$b=new stdClass();$a->x=(-1)**0.5;$b->x=(-1)**0.5;return $a!=$b && !($a<$b) && !($a>$b);");}
#[test] fn recursive_and_depth(){reject("<?php $a=new stdClass();$b=new stdClass();$a->x=$a;$b->x=$b;return $a==$b;",Error::ResourceLimit);reject("<?php $a=new stdClass();$b=new stdClass();for($i=0;$i<33;$i++){$x=new stdClass();$y=new stdClass();$x->x=$a;$y->x=$b;$a=$x;$b=$y;}return $a==$b;",Error::ResourceLimit);}
#[test] fn unsupported_diagnostics(){reject("<?php $a=new stdClass();return $a==1;",Error::UnsupportedValue);check("<?php $a=new stdClass();$b=new stdClass();$a->x=1.0;$b->x='word';return $a!=$b;");}
#[test] fn cumulative_and_shared_budget(){reject("<?php $a=new stdClass();$b=new stdClass();$s='x';for($i=0;$i<20;$i++){$s.=$s;}$a->x=$s;$b->x=$s;for($i=0;$i<35;$i++){$v=$a==$b;}return 1;",Error::ResourceLimit);reject("<?php $a=new stdClass();$b=new stdClass();$s='x';for($i=0;$i<20;$i++){$s.=$s;}$a->x=$s;$b->x=$s;$x=[$s];$y=[$s];for($i=0;$i<24;$i++){$v=$a==$b;$w=$x===$y;}return 1;",Error::ResourceLimit);}
