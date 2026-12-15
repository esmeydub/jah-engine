#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},HeapError,Value};
fn check(source:&str,expected:i64){
    let p=compile(source.as_bytes(),DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous,ArrayMode::Segmented] {
        let (v,o)=p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert!(matches!(v,Value::Int(n) if n==expected)); assert!(o.is_empty());
    }
}
#[test] fn sequential_objects_reuse_slots(){check("<?php $i=0;while($i<70000){$a=new stdClass();$a->x=$i;$i=$i+1;}return $a->x;",69999);}
#[test] fn unreachable_cycles_reuse_slots(){check("<?php $i=0;while($i<35000){$a=new stdClass();$b=new stdClass();$a->next=$b;$b->next=$a;$i=$i+1;}return $i;",35000);}
#[test] fn repeated_alias_cells_reuse_slots(){check("<?php $i=0;while($i<70000){$a=$i;$b=&$a;unset($a);unset($b);$i=$i+1;}return $i;",70000);}
#[test] fn saved_frame_roots_survive_pressure(){check("<?php function prs_churn($n){$i=0;while($i<$n){$x=new stdClass();$i=$i+1;}return $i;}function prs_middle($n){$v=new stdClass();$v->x=9;$q=prs_churn($n);return $v->x;}$a=new stdClass();$a->x=31;$b=&$a;$r=prs_middle(70000);return $b->x+$r;",40);}
#[test] fn reachable_cycle_and_alias_survive(){check("<?php $a=new stdClass();$b=new stdClass();$a->next=$b;$b->next=$a;$a->x=44;$v=&$a;unset($a);unset($b);$i=0;while($i<70000){$tmp=new stdClass();$i=$i+1;}return $v->next->next->x;",44);}
#[test] fn returned_identity_survives_pressure(){check("<?php function prs_make(){$o=new stdClass();$o->x=17;return $o;}function prs_churn(){$i=0;while($i<70000){$a=new stdClass();$i=$i+1;}return $i;}$v=prs_make();$n=prs_churn();return $v->x+$n;",70017);}
#[test] fn flat_arrays_do_not_consume_identity_trace_budget(){check("<?php $a=[];$i=0;while($i<70000){$a[]=$i;$i=$i+1;}$i=0;while($i<70000){$o=new stdClass();$i=$i+1;}return $a[69999];",69999);}
#[test] fn truly_live_nodes_still_enforce_limit(){let p=compile(b"<?php $head=null;while(true){$x=new stdClass();$x->next=$head;$head=$x;}",DEFAULT_LIMITS).unwrap();for mode in [ArrayMode::Contiguous,ArrayMode::Segmented]{assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),Error::Heap(HeapError::Limit));}}
