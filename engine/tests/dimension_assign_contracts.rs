#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{execute,ArrayMode,Error,Instruction as I},ByteString,Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn run(src:&str,m:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(src.as_bytes(),DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,m)}
fn ok(src:&str){for m in MODES{let(v,o)=run(src,m).unwrap();assert!(matches!(v,Value::Bool(true)),"{src}");assert!(o.is_empty());}}
fn reject(src:&str,e:Error){for m in MODES{assert_eq!(run(src,m).unwrap_err(),e,"{src}");}}
#[test] fn direct(){ok("<?php $s='abc';$s[1]='x';$s[-1]='z';$s['+00']='y';return $s==='yxz';");}
#[test] fn extension(){ok("<?php $s='';$s[3]='x';$s[4]='y';return $s==='   xy';");ok("<?php $s='a';$s['03']='b';return $s==='a  b';");}
#[test] fn binary(){ok(r#"<?php $s="\x00\xff";$s[0]="\xff";$s[4]="\x00";return $s==="\xff\xff  \x00";"#);}
#[test] fn scalar_rhs(){ok("<?php $s='abc';$s[0]=0;$s[1]=9;$s[2]=true;return $s==='091';");}
#[test] fn alias_cow(){ok("<?php $s='ab';$r=&$s;$b=$s;$r[0]='x';$s[3]='z';return $r==='xb z' && $b==='ab';");}
#[test] fn nested_cow(){ok("<?php $a=['x'=>['ab']];$b=$a;$b['x'][0][-1]='z';return $a['x'][0]==='ab' && $b['x'][0]==='az';");}
#[test] fn property_identity(){ok("<?php $o=new stdClass();$o->s='ab';$p=$o;$r=&$o->s;$b=$r;$p->s[0]='x';return $r==='xb' && $o->s==='xb' && $b==='ab';");ok("<?php $o=new stdClass();$o->a=['ab'];$b=$o->a;$o->a[0][3]='z';return $b[0]==='ab' && $o->a[0]==='ab z';");}
#[test] fn ordinary_array_keys(){ok("<?php $a=[];$a['01']='x';$a[1]='y';$a[true]='z';$a[null]='q';return count($a)===3 && $a['01']==='x' && $a[1]==='z' && $a['']==='q';");}
#[test] fn computed_index_once(){ok("<?php function k(&$n){$n++;return 1;}$n=0;$s='ab';$s[k($n)]='z';return $s==='az' && $n===1;");}
#[test] fn unsupported_contexts(){for src in ["<?php $s='ab';$s[0].='x';","<?php $s='ab';$s[0]++;","<?php $s='ab';$s[4]??='x';","<?php $s='ab';$s[0][0]='x';","<?php $s='ab';$s[0]='xy';","<?php $s='ab';$s[0]='';","<?php $s='ab';$s[0]=false;","<?php $s='ab';$s[true]='x';","<?php $s='ab';$s[0.0]='x';","<?php $s='ab';$s['0e0']='x';"]{reject(src,Error::UnsupportedOperands);}}
#[test] fn bounds(){reject("<?php $s='a';$s[-2]='x';",Error::MissingStringOffset);reject("<?php $s='a';$s[-9223372036854775807-1]='x';",Error::MissingStringOffset);reject("<?php $s='a';$s[1048576]='x';",Error::ResourceLimit);reject("<?php $s='a';$s[9223372036854775807]='x';",Error::ResourceLimit);}
#[test] fn validated_even_unreachable(){let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::DimensionAssign{root:0,property:None,parents:vec![9],key:0,src:0,result:None}];assert_eq!(execute(&code,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);let code=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::DimensionAssign{root:0,property:Some(ByteString::from_bytes(b"abc",3).unwrap()),parents:vec![],key:9,src:0,result:None}];assert_eq!(execute(&code,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);}
const PRE:&str="<?php $s='a';for($i=0;$i<20;$i++){$s.=$s;}";
#[test] fn cumulative_copy_budget(){ok(&format!("{PRE}for($i=0;$i<63;$i++){{$t=$s;$t[0]='z';}}return $s[0]==='a' && $t[0]==='z';"));reject(&format!("{PRE}for($i=0;$i<64;$i++){{$t=$s;$t[0]='z';}}return true;"),Error::ResourceLimit);}
