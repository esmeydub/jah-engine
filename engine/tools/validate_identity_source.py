#!/usr/bin/env python3
"""Exact stdout/return comparison for variable aliases and stdClass identity."""
import json, random, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'identity-source'; work.mkdir()
cases = {
 'alias_copy': b"<?php $a=10;$b=&$a;$c=$b;$b=20;echo $a,':',$c;return $b;",
 'alias_rebind': b"<?php $a=1;$b=&$a;$c=3;$b=&$c;$b=4;unset($b);$b=5;echo $a,':',$c;return $b;",
 'undefined_self': b"<?php $b=&$a;echo $a===null;$a=&$a;$a=7;return $b;",
 'local_alias': b"<?php function prs_f($v){$x=&$v;$x=9;return $v;}$a=2;$b=&$a;echo prs_f($b),':',$a;return $b;",
 'foreach_alias': b"<?php $a=0;$v=&$a;foreach([1,2,3] as $v){echo $a;}return $a;",
 'binary_alias': b"<?php $a='\x00\xff';$b=&$a;$b=$b.'x';return $a;",
 'object_identity': b"<?php $a=new stdClass();$a->x=1;$b=$a;$b->x=2;$c=new stdClass();$c->x=2;echo $a->x,':',$a===$b,':',$a!==$c;return $a->x;",
 'object_frames': b"<?php function prs_make($v){$a=new stdClass();$a->x=$v;$a->self=$a;return $a;}function prs_change($a){$a->x=8;return $a;}$a=prs_make(1);$b=prs_change($a);echo $a===$b,':',$a->self->x;return $b->x;",
 'object_rebind': b"<?php $a=new stdClass();$a->x=4;$c=$a;$b=&$a;$b=new stdClass();$b->x=9;echo $a->x,':',$c->x;return $a!==$c;",
 'object_truth': b"<?php $a=new stdClass();if($a){echo 'yes';}return $a!==null;",
 'case_property': b"<?php $a=new STDCLASS();$a->x=4;$a->X=9;return $a->x*10+$a->X;",
 'property_cycle': b"<?php $a=new stdClass();$b=new stdClass();$a->next=$b;$b->next=$a;return $a->next->next===$a;",
}
rng=random.Random(713)
for i in range(12):
    n=rng.randrange(3,120); k=rng.randrange(2,9)
    cases[f'generated-{i:02}']=f"<?php $a=new stdClass();$a->x={k};$b=$a;$v=0;$w=&$v;for($i=0;$i<{n};$i=$i+1){{$w=$w+$b->x;}}$a->x=$v;echo $b->x;return $v;".encode()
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
        rows.append(row);(out/'identity-source-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'IDENTITY_SOURCE {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 25');sys.exit(0)
negative={
 'object_array_return':(b'<?php $a=[new stdClass()];return $a;',b'UnsupportedValue'),
 'nested_object_return':(b'<?php return [[new stdClass()]];',b'UnsupportedValue'),
 'missing_property':(b'<?php $a=new stdClass();return $a->missing;',b'MissingProperty'),
 'object_return':(b'<?php return new stdClass();',b'UnsupportedValue'),
 'dynamic_property':(b'<?php $a=new stdClass();$a->$x=1;',b'compile error'),
 'nested_property_alias':(b'<?php $a=new stdClass();$b=&$a->x->y;',b'compile error'),
 'class':(b'<?php $a=new Other();',b'compile error'),
 'nested_element_alias_depth_three':(b'<?php $a=[[[1]]];$b=&$a[0][0][0];',b'compile error'),
 'heap_limit':(b'<?php $head=null;while(true){$x=new stdClass();$x->next=$head;$head=$x;}',b'Heap(Limit)'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'IDENTITY_SOURCE_REJECTION {name}: PASS (both modes)',flush=True)
print('IDENTITY_SOURCE_DIFFERENTIAL_EXECUTIONS: 50')
print('IDENTITY_SOURCE_REJECTION_EXECUTIONS: 18')
print('NATIVE_IDENTITY_SOURCE: PASS')
