#!/usr/bin/env python3
"""Exact stdout/return comparison for logical control and for loops."""
import json, random, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'control-source'; work.mkdir()
cases = {
 'skip_division': b"<?php return false && (1/0);",
 'skip_undefined': b"<?php return true || $missing;",
 'effects': b"<?php function prs_logic($v){echo $v;return $v;}$a=prs_logic(0)&&prs_logic(2);$b=prs_logic(1)||prs_logic(3);return $a||$b;",
 'truth': b"<?php echo ![],![1],!'0',!!'00',!null;return !![1];",
 'precedence': b"<?php return true||false&&false;",
 'negation': b"<?php return !(2*3<7)||!false&&true;",
 'comparisons': b"<?php echo 3>2,3>=3,3<=3,3.5>3,2!==2.0;return 9223372036854775807>9223372036854775806;",
 'continue_break': b"<?php $s=0;for($i=0;$i<10;$i=$i+1){if($i===2){continue;}if($i===5){break;}$s=$s+$i;}echo $i;return $s;",
 'empty_clauses': b"<?php $i=0;for(;;){$i=$i+1;if($i>=3){break;}}return $i;",
 'zero_iterations': b"<?php $s=7;for($i=0;false;$i=$i+1){$s=0;}return $s;",
 'nested': b"<?php $s=0;for($i=0;$i<3;$i=$i+1){foreach([1,2,3] as $x){if($x===2){continue;}$s=$s+$x;}}return $s;",
 'array_index': b"<?php $a=[0,1];return !$a[0]&&!!$a[1];",
}
rng=random.Random(712)
for i in range(12):
    n=rng.randrange(3,120); k=rng.randrange(2,9)
    cases[f'generated-{i:02}']=f"<?php $s=0;for($i=0;$i<{n};$i=$i+1){{if($i%{k}===0||$i<2){{continue;}}$s=$s+$i;}}echo $s;return $s;".encode()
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
        rows.append(row);(out/'control-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'CONTROL {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={
 'eager_error':(b'<?php return true && (1/0);',b'DivisionByZero'),
 'eager_undefined':(b'<?php return false || $missing;',b'UndefinedSlot'),
 'syntax':(b'<?php return false && @;',b'compile error'),
 'multi_init':(b'<?php for($i=0,;;){}',b'compile error'),
 'increment':(b'<?php for(;;$a[]++){}',b'compile error'),
 'comparison':(b'<?php return 1<=2>0;',b'compile error'),
 'fuel':(b'<?php for(;;){}',b'StepLimit'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'CONTROL_REJECTION {name}: PASS (both modes)',flush=True)
print('CONTROL_DIFFERENTIAL_EXECUTIONS: 48')
print('CONTROL_REJECTION_EXECUTIONS: 14')
print('NATIVE_CONTROL: PASS')
