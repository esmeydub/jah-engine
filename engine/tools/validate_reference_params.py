#!/usr/bin/env python3
"""Exact stdout/return comparison for scalar and object variable reference parameters."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'reference-params'; work.mkdir()
cases = {
 'forward': b"<?php $x=3;BUMP($x);return $x;function bump(&$v){$v=$v+2;}",
 'same_cell': b"<?php function f(&$a,&$b){$a=9;$b=$b+2;}$x=1;f($x,$x);return $x;",
 'value_first': b"<?php function f($a,&$b){$b=9;return $a;}$x=2;$v=f($x,$x);return $v*10+$x;",
 'reference_first': b"<?php function f(&$a,$b){$a=4;return $b;}$x=1;$r=f($x,$x);return $r*10+$x;",
 'forwarding': b"<?php function a(&$x,$n){if($n>0){$x=$x+1;b($x,$n-1);}}function b(&$x,$n){a($x,$n);}$x=0;a($x,10);return $x;",
 'unset': b"<?php function f(&$x){unset($x);$x=7;}$v=12;f($v);return $v;",
 'rebind': b"<?php function f(&$x){$y=4;$x=&$y;$x=6;}$v=12;f($v);return $v;",
 'undefined': b"<?php function f(&$x){if($x===null){$x=8;}}f($a);return $a;",
 'object_replace': b"<?php function f(&$x){$x=new stdClass();$x->v=4;}$a=new stdClass();$a->v=7;$b=$a;f($a);return $a->v*10+$b->v;",
 'gc': b"<?php function f(&$x){$i=0;while($i<70000){$o=new stdClass();$i=$i+1;}$x=$x+1;}$x=5;f($x);return $x;",
 'existing_alias': b"<?php function f(&$x){$x=7;}$a=2;$b=&$a;f($b);return $a;",
 'return_value': b"<?php function f(&$x){$x=8;return $x;}$x=1;$r=f($x);$r=3;return $x;",
 'binary': b"<?php function f(&$x){$x=$x.'b';}$x='a';f($x);return $x;",
 'short_circuit': b"<?php function f(&$x){$x=7;return true;}$x=1;$a=false&&f($x);return $x;",
 'nested_argument': b"<?php function f(&$x,$v){$x=$x+$v;}function g(&$x){$x=8;return 2;}$x=1;f($x,g($x));return $x;",
 'object_property': b"<?php function f(&$x){$x->v=10;}$a=new stdClass();$a->v=2;f($a);return $a->v;",
}
for i in range(8):
    cases[f'generated-{i:02}']=f"<?php function prs_add(&$x,$n){{$x=$x+$n;}}$x={i};$j=0;while($j<{i+3}){{prs_add($x,2);$j=$j+1;}}return $x;".encode()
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
        rows.append(row);(out/'reference-params-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'REFERENCE_PARAM {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={
 'literal':(b'<?php function f(&$x){} f(1);',b'compile error'),
 'expression':(b'<?php function f(&$x){} $x=1;f($x+1);',b'compile error'),
 'element':(b'<?php function f(&$x){} $a=[[1]];f($a[0]);',b'compile error'),
 'nested_property':(b'<?php function f(&$x){} $a=new stdClass();f($a->x->y);',b'compile error'),
 'array_literal':(b'<?php function f(&$x){} f([1]);',b'compile error'),
 'return_reference':(b'<?php function &f(){}',b'compile error'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'REFERENCE_PARAM_REJECTION {name}: PASS (both modes)',flush=True)
print('REFERENCE_PARAM_DIFFERENTIAL_EXECUTIONS: 48')
print('REFERENCE_PARAM_REJECTION_EXECUTIONS: 12')
print('NATIVE_REFERENCE_PARAMETERS: PASS')
