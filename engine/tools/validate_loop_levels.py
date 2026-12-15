#!/usr/bin/env python3
"""Exact stdout/return comparison for loop-levels values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'loop-levels'; work.mkdir()
cases = {'break_two': b'<?php $s=0;while(true){while(true){$s=7;break 2;}$s=99;}return $s;', 'continue_for': b'<?php $s=0;for($i=0;$i<4;$i++){while(true){$s+=$i;continue 2;}$s=99;}return $s;', 'continue_do': b'<?php $i=0;$s=0;do{$i++;foreach([1,2] as $v){$s+=$i;continue 2;}$s=99;}while($i<4);return $s;', 'continue_foreach': b'<?php $s=0;foreach([1,2,3] as $x){foreach([4,5] as $y){$s+=$x*10+$y;continue 2;}$s=99;}return $s;', 'break_foreach': b'<?php $a=[1,2];foreach($a as $x){foreach([3,4] as $y){break 2;}}$a[0]=8;return $a[0]*10+$x;', 'break_three': b'<?php $s=0;while(true){for(;;){foreach([4,5] as $v){$s=$v;break 3;}}}return $s;', 'continue_three': b'<?php $s=0;for($i=0;$i<3;$i++){foreach([1,2] as $x){do{$s+=$i+1;continue 3;}while(true);}}return $s;', 'explicit_one': b'<?php $s=0;foreach([1,2,3] as $x){if($x===1){continue 1;}if($x===3){break 1;}$s+=$x;}return $s;', 'parenthesized': b'<?php while(true){while(true){break (2);}}return 8;', 'condition_list': b'<?php $s=0;for($i=0;false,$i<4;$i++){$s+=$i;}return $s;', 'condition_effect': b'<?php function g(&$x){$x++;echo $x;return false;}$i=0;$s=0;for(;g($i),$i<4;){$s+=$i;}return $s;', 'condition_last_false': b'<?php $s=1;for(;true,false;){$s=99;}return $s;', 'condition_no_truth': b'<?php $s=0;$a=[1,2];for($i=0;$a,$i<3;$i++){$s+=$i;}return $s;', 'function_loops': b'<?php function f($n){foreach([1,2] as $v){while(true){return $n+$v;}}return 0;}return f(9);', 'alias_loop': b'<?php $s=0;$r=&$s;for($i=0;$i<4;$i++){foreach([1,2] as $x){$r+=$i;continue 2;}}return $s;', 'after_cleanup': b'<?php $a=[1,2];$s=0;for($i=0;$i<3;$i++){foreach($a as $x){foreach($a as $y){$s+=$x+$y;continue 3;}}}$a[0]=7;return $s*10+$a[0];', 'generated-00': b'<?php $s=0;for($i=0;true,$i<2;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;', 'generated-01': b'<?php $s=0;for($i=0;true,$i<3;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;', 'generated-02': b'<?php $s=0;for($i=0;true,$i<4;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;', 'generated-03': b'<?php $s=0;for($i=0;true,$i<5;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;', 'generated-04': b'<?php $s=0;for($i=0;true,$i<6;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;', 'generated-05': b'<?php $s=0;for($i=0;true,$i<7;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;', 'generated-06': b'<?php $s=0;for($i=0;true,$i<8;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;', 'generated-07': b'<?php $s=0;for($i=0;true,$i<9;$i++){foreach([2,3] as $x){foreach([4,5] as $y){$s+=$i+$x+$y;continue 3;}}}return $s;'}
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
        rows.append(row);(out/'loop-levels-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'LOOP_LEVELS {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={'zero': (b'<?php while(true){break 0;}', b'compile error'), 'negative': (b'<?php while(true){continue -1;}', b'compile error'), 'float': (b'<?php while(true){break 1.0;}', b'compile error'), 'variable': (b'<?php $n=1;while(true){break $n;}', b'compile error'), 'too_deep': (b'<?php while(true){continue 2;}', b'compile error'), 'outside': (b'<?php break 1;', b'compile error'), 'overflow': (b'<?php while(true){break 9999999999999999999999999999;}', b'compile error'), 'expr': (b'<?php while(true){break 1+1;}', b'compile error'), 'bad_condition': (b'<?php for(;true,;){}', b'compile error'), 'fuel': (b'<?php while(true){while(true){continue 2;}}', b'StepLimit')}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'LOOP_LEVELS_REJECTION {name}: PASS (both modes)',flush=True)
print('LOOP_LEVELS_DIFFERENTIAL_EXECUTIONS: 48')
print('LOOP_LEVELS_REJECTION_EXECUTIONS: 20')
print('NATIVE_LOOP_LEVELS: PASS')
