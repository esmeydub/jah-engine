#!/usr/bin/env python3
"""Exact stdout/return comparison for user-defined positional functions."""
import json, random, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'function-source'; work.mkdir()
cases = {
    'forward': b"<?php echo PR_ADD(2,3);return pr_add(4,5);function pr_add($a,$b){return $a+$b;}",
    'locals': b"<?php $x=99;function prs_local($x){$x=$x+1;return $x;}echo prs_local(4),':',$x;return $x;",
    'factorial': b"<?php function prs_fac($n){if($n<2){return 1;}return $n*prs_fac($n-1);}return prs_fac(12);",
    'mutual': b"<?php function prs_even($n){if($n===0){return true;}return prs_odd($n-1);}function prs_odd($n){if($n===0){return false;}return prs_even($n-1);}echo prs_even(18);return prs_odd(19);",
    'array_cow': b"<?php function prs_change($a){$a[0]=99;$a[]=30;return $a;}$a=[10,20];$b=prs_change($a);echo $a[0],':',$b[0];return $b;",
    'mixed_array': b"<?php function prs_change($a){unset($a['x']);$a['z']=5;return $a;}$a=['x'=>3,1=>4];$b=prs_change($a);echo count($a);return $b;",
    'output': b"<?php function prs_say($a){echo $a;}function prs_outer(){prs_say('a');return prs_say('b');}echo 'x';$v=prs_outer();echo 'y';return $v;",
    'nested_args': b"<?php function prs_out($x){echo $x;return $x;}function prs_sub($a,$b){return $a-$b;}return prs_sub(prs_out(5),prs_out(3));",
    'binary': b"<?php function prs_join($x,$y){return $x.$y;}return prs_join('\x00\xff','a');",
    'scope_loop': b"<?php function prs_sum($a){$s=0;foreach($a as $v){$s=$s+$v;}return $s;}$s=0;foreach([1,2,3] as $v){$s=$s+prs_sum([$v,10]);}echo $s;return $s;",
    'after_return': b"<?php return prs_late();function prs_late(){return 42;}",
    'empty_return': b"<?php function prs_empty(){return;}return prs_empty();",
}
rng=random.Random(711)
for i in range(12):
    n=rng.randrange(3,120); k=rng.randrange(2,9)
    cases[f'generated-{i:02}']=f"<?php function prs_gen($a,$b){{return $a*$b+1;}}$i=0;$s=0;while($i<{n}){{$s=$s+prs_gen($i,{k});$i=$i+1;}}echo $s;return $s;".encode()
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
        rows.append(row);(out/'function-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'FUNCTION {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={
 'unknown':(b'<?php prs_missing();',b'compile error'),
 'duplicate':(b'<?php function f(){} function F(){}',b'compile error'),
 'arity':(b'<?php function f($x){} f();',b'compile error'),
 'nested':(b'<?php function f(){function g(){}}',b'compile error'),
 'reference_literal':(b'<?php function f(&$v){} f(1);',b'compile error'),
 'default':(b'<?php function f($x=$y+2){}',b'compile error'),
 'depth':(b'<?php function f(){return f();}return f();',b'CallDepth'),
 'scope':(b'<?php function f(){return $x;}$x=4;return f();',b'UndefinedSlot'),
 'fuel':(b'<?php function f(){while(true){}} f();',b'StepLimit'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'FUNCTION_REJECTION {name}: PASS (both modes)',flush=True)
print('FUNCTION_DIFFERENTIAL_EXECUTIONS: 48')
print('FUNCTION_REJECTION_EXECUTIONS: 18')
print('NATIVE_FUNCTIONS: PASS')
