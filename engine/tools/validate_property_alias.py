#!/usr/bin/env python3
"""Exact stdout/return comparison for simple property reference bindings."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'property-alias'; work.mkdir()
cases = {
 'from_property': b'<?php $o=new stdClass();$o->x=1;$a=&$o->x;$a=9;return $o->x;',
 'write_through': b'<?php $o=new stdClass();$o->x=1;$a=&$o->x;$o->x=9;return $a;',
 'missing': b'<?php $o=new stdClass();$a=&$o->x;echo $a===null;$a=7;return $o->x;',
 'bind_variable': b'<?php $o=new stdClass();$a=1;$o->x=&$a;$o->x=5;return $a;',
 'bind_property': b'<?php $o=new stdClass();$p=new stdClass();$p->y=3;$o->x=&$p->y;$o->x=8;return $p->y;',
 'rebind': b'<?php $o=new stdClass();$a=1;$b=2;$o->x=&$a;$o->x=&$b;$o->x=8;return [$a,$b];',
 'unset_property': b'<?php $o=new stdClass();$o->x=1;$a=&$o->x;unset($o->x);$o->x=5;$a=8;return [$a,$o->x];',
 'unset_variable': b'<?php $o=new stdClass();$o->x=1;$a=&$o->x;unset($a);$a=5;return $o->x;',
 'param': b'<?php function f(&$x){$x=$x+3;}$o=new stdClass();$o->x=2;f($o->x);return $o->x;',
 'missing_param': b'<?php function f(&$x){if($x===null){$x=8;}}$o=new stdClass();f($o->x);return $o->x;',
 'param_twice': b'<?php function f(&$a,&$b){$a=9;$b=$b+2;}$o=new stdClass();$o->x=1;f($o->x,$o->x);return $o->x;',
 'array_cow': b'<?php $o=new stdClass();$a=[[1]];$o->x=$a;$b=&$o->x;$b[0][0]=8;return [$a,$o->x];',
 'array_ref_param': b'<?php function f(&$a){$a[]=3;}$o=new stdClass();$o->a=[1,2];f($o->a);return $o->a;',
 'gc': b'<?php function churn(){$i=0;while($i<70000){$x=new stdClass();$i=$i+1;}}$o=new stdClass();$p=new stdClass();$p->v=7;$o->x=&$p;unset($p);churn();return $o->x->v;',
 'gc_cycle': b'<?php function make(){$o=new stdClass();$o->x=&$o;return $o;}function churn(){$i=0;while($i<70000){$x=new stdClass();$i=$i+1;}}$a=make();$a->v=3;churn();return $a->x->v;',
 'argument_snapshot': b'<?php function f(&$a,$b){$a=$a+$b;}function g(&$x){$x=8;return 2;}$o=new stdClass();$o->x=1;f($o->x,g($o->x));return $o->x;',
 'generated-00': b'<?php $o=new stdClass();$a=0;$o->x=&$a;$i=0;while($i<3){$o->x=$o->x+2;$i=$i+1;}return $a;',
 'generated-01': b'<?php $o=new stdClass();$a=1;$o->x=&$a;$i=0;while($i<4){$o->x=$o->x+2;$i=$i+1;}return $a;',
 'generated-02': b'<?php $o=new stdClass();$a=2;$o->x=&$a;$i=0;while($i<5){$o->x=$o->x+2;$i=$i+1;}return $a;',
 'generated-03': b'<?php $o=new stdClass();$a=3;$o->x=&$a;$i=0;while($i<6){$o->x=$o->x+2;$i=$i+1;}return $a;',
 'generated-04': b'<?php $o=new stdClass();$a=4;$o->x=&$a;$i=0;while($i<7){$o->x=$o->x+2;$i=$i+1;}return $a;',
 'generated-05': b'<?php $o=new stdClass();$a=5;$o->x=&$a;$i=0;while($i<8){$o->x=$o->x+2;$i=$i+1;}return $a;',
 'generated-06': b'<?php $o=new stdClass();$a=6;$o->x=&$a;$i=0;while($i<9){$o->x=$o->x+2;$i=$i+1;}return $a;',
 'generated-07': b'<?php $o=new stdClass();$a=7;$o->x=&$a;$i=0;while($i<10){$o->x=$o->x+2;$i=$i+1;}return $a;',
}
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
        rows.append(row);(out/'property-alias-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'PROPERTY_ALIAS {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 25');sys.exit(0)
negative={
 'nested_alias':(b'<?php $a=new stdClass();$b=&$a->x->y;',b'compile error'),
 'dynamic_alias':(b'<?php $a=new stdClass();$b=&$a->$k;',b'compile error'),
 'nested_element_alias_depth_three':(b'<?php $a=[[[1]]];$b=&$a[0][0][0];',b'compile error'),
 'non_object':(b'<?php $a=1;$b=&$a->x;',b'UnsupportedOperands'),
 'non_object_bind':(b'<?php $a=1;$b=2;$a->x=&$b;',b'UnsupportedOperands'),
 'nested_parameter':(b'<?php function f(&$x){} $a=new stdClass();f($a->x->y);',b'compile error'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'PROPERTY_ALIAS_REJECTION {name}: PASS (both modes)',flush=True)
print('PROPERTY_ALIAS_DIFFERENTIAL_EXECUTIONS: 50')
print('PROPERTY_ALIAS_REJECTION_EXECUTIONS: 12')
print('NATIVE_PROPERTY_ALIASES: PASS')
