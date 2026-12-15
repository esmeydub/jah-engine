#!/usr/bin/env python3
"""Exact stdout/return comparison for compound values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'compound'; work.mkdir()
cases = {
 'nested_cow': b"<?php $a=[[1,2],['x'=>3]];$b=$a;$b[0][1]=9;$b[1]['x']=4;$b[0][]=5;return [$a,$b];",
 'nested_read': b"<?php $a=['x'=>[2,3]];return $a['x'][1];",
 'alias': b"<?php $a=[1,2];$b=&$a;$c=$b;$b[0]=9;$a[]=5;unset($b[1]);return [$a,$b,$c];",
 'param': b"<?php function f(&$x){$x[0][0]=8;$x[]=3;}function g($x){$x[0][0]=5;return $x;}$a=[[1]];$b=g($a);f($a);return [$a,$b];",
 'object_identity': b"<?php $o=new stdClass();$o->x=1;$a=[[$o]];$b=$a;$p=$b[0][0];$p->x=9;return $a[0][0]->x;",
 'object_cycle': b"<?php function make(){$o=new stdClass();$o->x=8;$a=[$o];$o->a=$a;return $a;}function churn(){$i=0;while($i<70000){$o=new stdClass();$i=$i+1;}}$a=make();churn();return $a[0]->a[0]->x;",
 'reference_gc': b"<?php function make(){$o=new stdClass();$o->x=7;return [[$o]];}function churn(&$a){$i=0;while($i<70000){$o=new stdClass();$i=$i+1;}return $a[0][0]->x;}$a=make();$b=&$a;return churn($b);",
 'foreach': b"<?php $a=[[1,2],[3,4]];$s=0;foreach($a as $v){foreach($v as $x){$s=$s+$x;}}return $s;",
 'self_snapshot': b"<?php $a=[7];$a[]=$a;return $a;",
 'property_array': b"<?php $o=new stdClass();$a=[1,2];$o->v=$a;$a[0]=9;return [$o->v,$a];",
 'ref_replace': b"<?php $a=1;$b=&$a;$b=[[4]];return $a;",
 'ref_detach': b"<?php $a=[1];$b=&$a;unset($b);$b=[2];return [$a,$b];",
 'remove_identity': b"<?php $a=[new stdClass(),7];unset($a[0]);return $a;",
 'replace_identity': b"<?php $a=[new stdClass()];$b=$a;$a[0]=9;return $a;",
 'object_iteration': b"<?php $o=new stdClass();$o->v=4;$a=[$o];foreach($a as $x){$x->v=8;}return $o->v;",
 'nested_append': b"<?php $a=[['x'=>[2]]];$a[0]['x'][]=3;return $a;",
}
for i in range(8):
    cases[f'generated-{i:02}']=f"<?php $a=[[{i},2]];$b=$a;$b[0][0]={i+10};$b[0][]={i+20};return [$a,$b];".encode()
cases['nested_element_alias_exact_now_admitted']=b'<?php $a=[[1]];$b=&$a[0][0];'
assert len(cases)==25
rows=[]
for name,src in cases.items():
    p=work/(name+'.php');p.write_bytes(src)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or b'Warning' in a.stdout or b'Warning' in a.stderr: raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle_only: print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        cmd=[str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())]
        b=subprocess.run(cmd,capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
        rows.append(row);(out/'compound-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'COMPOUND {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 25');sys.exit(0)
negative={
 'scalar_intermediate':(b'<?php $a=[1];$a[0][1]=2;',b'UnsupportedOperands'),
 'scalar_parent':(b'<?php $a=[1];$a[0][1]=2;',b'UnsupportedOperands'),
 'depth':(b'<?php $a=[];$i=0;while($i<40){$a=[$a];$i=$i+1;}',b'LimitExceeded'),
 'escape':(b'<?php return [[new stdClass()]];',b'UnsupportedValue'),
 'nested_element_alias_depth_three':(b'<?php $a=[[[1]]];$b=&$a[0][0][0];',b'compile error'),
 'unset_append':(b'<?php $a=[[1]];unset($a[0][]);',b'compile error'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'COMPOUND_REJECTION {name}: PASS (both modes)',flush=True)
print('COMPOUND_DIFFERENTIAL_EXECUTIONS: 50')
print('COMPOUND_REJECTION_EXECUTIONS: 12')
print('NATIVE_COMPOUND_VALUES: PASS')
