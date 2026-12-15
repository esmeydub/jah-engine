#!/usr/bin/env python3
"""Observe compatible results after repeated allocation pressure, not PHP GC timing/counts."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'gc-execution';work.mkdir()
cases={
 'objects':("<?php $i=0;while($i<70000){$a=new stdClass();$a->x=$i;$i=$i+1;}return $a->x;",69999),
 'cycles':("<?php $i=0;while($i<35000){$a=new stdClass();$b=new stdClass();$a->next=$b;$b->next=$a;$i=$i+1;}return $i;",35000),
 'alias_cells':("<?php $i=0;while($i<70000){$a=$i;$b=&$a;unset($a);unset($b);$i=$i+1;}return $i;",70000),
 'frames':("<?php function prs_churn($n){$i=0;while($i<$n){$x=new stdClass();$i=$i+1;}return $i;}function prs_middle($n){$v=new stdClass();$v->x=9;$q=prs_churn($n);return $v->x;}$a=new stdClass();$a->x=31;$b=&$a;$r=prs_middle(70000);return $b->x+$r;",40),
 'reachable_cycle':("<?php $a=new stdClass();$b=new stdClass();$a->next=$b;$b->next=$a;$a->x=44;$v=&$a;unset($a);unset($b);$i=0;while($i<70000){$tmp=new stdClass();$i=$i+1;}return $v->next->next->x;",44),
 'return_object':("<?php function prs_make(){$o=new stdClass();$o->x=17;return $o;}function prs_churn(){$i=0;while($i<70000){$a=new stdClass();$i=$i+1;}return $i;}$v=prs_make();$n=prs_churn();return $v->x+$n;",70017),
 'large_flat':("<?php $a=[];$i=0;while($i<70000){$a[]=$i;$i=$i+1;}$i=0;while($i<70000){$o=new stdClass();$i=$i+1;}return $a[69999];",69999),
 'alias_object':("<?php $a=new stdClass();$a->x=81;$b=&$a;unset($a);$i=0;while($i<70000){$o=new stdClass();$i=$i+1;}return $b->x;",81),
}
for i in range(8):
    n=4100+i*613;v=10+i
    cases[f'generated-{i:02}']=(f"<?php $keep=new stdClass();$keep->x={v};$a=&$keep;$i=0;while($i<{n}){{$x=new stdClass();$x->n=$i;$i=$i+1;}}return $a->x+$x->n;",v+n-1)
rows=[]
for name,(src,expected) in cases.items():
    p=work/(name+'.php');p.write_text(src)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=60)
    if a.returncode or a.stdout or a.stderr!=f'integer:{expected}\n'.encode():raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if not oracle:
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=60)
            row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
            rows.append(row);(out/'gc-execution-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
            if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print(f'GC_EXECUTION {name}: '+('ORACLE PASS' if oracle else 'PASS (both modes)'),flush=True)
if oracle: print(f'ORACLE_CASES: {len(cases)}');sys.exit(0)
assert len(rows)==32
print('GC_EXECUTION_DIFFERENTIAL_EXECUTIONS: 32')
print('NATIVE_ALLOCATION_PRESSURE_GC: PASS')
