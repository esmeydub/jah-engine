#!/usr/bin/env python3
"""Exact stdout/return comparison for expressions-defaults values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'expressions-defaults'; work.mkdir()
cases = {'forward_default': b'<?php return f(5);function f($a,$b=7){return $a+$b;}', 'all_defaults': b'<?php function f($a=3,$b=4){return $a*$b;}return [f(),f(5),f(5,6)];', 'null_override': b'<?php function f($x=3){return $x;}return [f(),f(null)];', 'scalar_defaults': b"<?php function f($a=-3,$b=-0.0,$c=true,$d=false,$e=null,$f='x'){return [$a,$b,$c,$d,$e,$f];}return f();", 'binary_default': b"<?php function f($s='\x00\xff'){echo $s;return $s;}return f();", 'byref_required': b'<?php function f(&$x,$n=5){$x+=$n;}$a=2;f($a);return $a;', 'recursion': b'<?php function f($n,$step=2){if($n<1){return 0;}return 1+f($n-$step);}return f(10);', 'fresh_string': b"<?php function f($s='a'){$s.='b';return $s;}return [f(),f(),f('z')];", 'ternary_skip': b'<?php return true ? 7 : 1/0;', 'ternary_skip_true': b'<?php return false ? 1/0 : 9;', 'ternary_short': b"<?php return [0?:8,5?:8,'0'?:'a','x'?:'b',null?:3];", 'ternary_effects': b'<?php function f(&$a,$x=2){$a+=$x;return $a;}$a=0;$v=false?f($a,10):f($a);return [$a,$v];', 'ternary_nested': b'<?php return [true ? (false?1:2):3,(false?1:2)?3:4,true?false?1:2:3];', 'ternary_precedence': b'<?php return [false||true?5:6,false&&true?5:6,1+2===3?8:9];', 'ternary_arrays': b'<?php $a=[1];$b=true?$a:[2];$b[0]=7;return [$a[0],$b[0]];', 'ternary_objects': b'<?php $a=new stdClass();$a->x=3;$b=true?$a:new stdClass();$b->x=7;return $a->x;', 'generated-00': b'<?php function f($x,$k=2){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;', 'generated-01': b'<?php function f($x,$k=3){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;', 'generated-02': b'<?php function f($x,$k=4){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;', 'generated-03': b'<?php function f($x,$k=5){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;', 'generated-04': b'<?php function f($x,$k=6){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;', 'generated-05': b'<?php function f($x,$k=7){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;', 'generated-06': b'<?php function f($x,$k=8){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;', 'generated-07': b'<?php function f($x,$k=9){return $x%2===0?$x*$k:$k;}$s=0;for($i=0;$i<30;$i++){$s+=f($i);}return $s;'}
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
        rows.append(row);(out/'expressions-defaults-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'EXPRESSIONS_DEFAULTS {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={'nonliteral_default': (b'<?php function f($x=$y+2){}', b'compile error'), 'reference_default': (b'<?php function f(&$x=1){}', b'compile error'), 'required_after_default': (b'<?php function f($x=1,$y){}', b'compile error'), 'missing_required': (b'<?php function f($x,$y=1){} f();', b'compile error'), 'extra_argument': (b'<?php function f($x=1){} f(1,2);', b'compile error'), 'chained_ternary': (b'<?php return true?1:2?3:4;', b'compile error'), 'malformed_branch': (b'<?php return true?1:;', b'compile error'), 'coalesce': (b'<?php return null??;', b'compile error')}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'EXPRESSIONS_DEFAULTS_REJECTION {name}: PASS (both modes)',flush=True)
print('EXPRESSIONS_DEFAULTS_DIFFERENTIAL_EXECUTIONS: 48')
print('EXPRESSIONS_DEFAULTS_REJECTION_EXECUTIONS: 16')
print('NATIVE_EXPRESSIONS_DEFAULTS: PASS')
