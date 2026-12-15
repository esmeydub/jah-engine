#!/usr/bin/env python3
"""Exact stdout/return comparison for array-path values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'array-path'; work.mkdir()
cases = {
 'undefined_root': b"<?php $a['x'][0]=5;return $a;",
 'null_root': b"<?php $a=null;$a[]=4;return $a;",
 'missing_parent': b"<?php $a=[];$a[0]['x'][1]=3;return $a;",
 'null_parent': b"<?php $a=[null];$a[0]['x']=3;return $a;",
 'reference_root': b"<?php $a=null;$b=&$a;$b[0][0]=8;return $a;",
 'unset_nested_cow': b"<?php $a=[[1,2,3]];$b=$a;unset($b[0][1]);$b[0][]=4;return [$a,$b];",
 'unset_missing': b"<?php $a=[null];$b=null;unset($a[0][1],$a[1][2],$b[0][1]);return $a;",
 'property_create': b"<?php $o=new stdClass();$o->a['x'][0]=7;$o->a['x'][]=8;return $o->a;",
 'property_null': b"<?php $o=new stdClass();$o->a=null;$o->a[]=7;return $o->a;",
 'property_cow': b"<?php $o=new stdClass();$a=[[1,2]];$o->a=$a;$o->a[0][0]=9;unset($o->a[0][1]);return [$a,$o->a];",
 'property_ref': b"<?php $o=new stdClass();$a=null;$o->a=&$a;$o->a[0][]=3;$o->a[0][]=8;unset($o->a[0][0]);return $a;",
 'property_unset_missing': b"<?php $o=new stdClass();unset($o->a[0][1]);$o->a=null;unset($o->a[0]);return $o->a;",
 'property_alias_copy': b"<?php $o=new stdClass();$o->a=[[1]];$a=&$o->a;$b=$a;$o->a[0][0]=8;return [$a,$b];",
 'property_gc': b"<?php function churn(){$i=0;while($i<70000){$x=new stdClass();$i=$i+1;}}function make(){$o=new stdClass();$p=new stdClass();$p->v=7;$o->a[0][0]=$p;return $o;}$o=make();churn();return $o->a[0][0]->v;",
 'unset_identity': b"<?php $o=new stdClass();$o->a=[[new stdClass(),3]];unset($o->a[0][0]);return $o->a;",
 'key_read_after_call': b"<?php function f(&$k){$k=1;return 9;}$a=[[0,0],[0,0]];$k=0;$a[$k][$k]=f($k);return $a;",
}
for i in range(8):
    cases[f'generated-{i:02}']=f"<?php $o=new stdClass();$o->a[{i}]['x']=1;$b=$o->a;$o->a[{i}]['y']=2;unset($o->a[{i}]['x']);return [$b,$o->a];".encode()
assert len(cases)==24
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
        rows.append(row);(out/'array-path-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'ARRAY_PATH {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={
 'scalar_parent':(b'<?php $a=[1];$a[0][1]=2;',b'UnsupportedOperands'),
 'scalar_property':(b'<?php $o=new stdClass();$o->a=1;$o->a[]=2;',b'UnsupportedOperands'),
 'non_object':(b'<?php $o=1;$o->a[]=2;',b'UnsupportedOperands'),
 'unset_scalar':(b'<?php $a=[1];unset($a[0][1]);',b'UnsupportedOperands'),
 'unset_append':(b'<?php $a=[[1]];unset($a[0][]);',b'compile error'),
 'intermediate_append':(b'<?php $o=new stdClass();$o->a[][0]=1;',b'compile error'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'ARRAY_PATH_REJECTION {name}: PASS (both modes)',flush=True)
print('ARRAY_PATH_DIFFERENTIAL_EXECUTIONS: 48')
print('ARRAY_PATH_REJECTION_EXECUTIONS: 12')
print('NATIVE_ARRAY_PATHS: PASS')
