#!/usr/bin/env python3
"""Exact stdout/return comparison for foreach by value, unset and loop control."""
import json, random, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'iteration-source'; work.mkdir()
cases = {
    'dense': b"<?php $a=[10,20,30];$s=0;foreach($a as $v){$s=$s+$v;}echo $s;return $s;",
    'mixed': b"<?php $a=['\x00\xff'=>4,-3=>5,'01'=>6,7];foreach($a as $k=>$v){echo $k,':',$v,';';}return $a;",
    'mutation': b"<?php $a=[10,20,30];foreach($a as $k=>$v){echo $k,':',$v,';';$a[1]=99;unset($a[2]);$a[]=40;}return $a;",
    'empty': b"<?php $v=9;$k='old';foreach([] as $k=>$v){echo 'bad';}echo $v;return $k;",
    'same_destination': b"<?php foreach([10,20] as $v=>$v){echo $v;}return $v;",
    'source_reassign': b"<?php $a=[4,5];foreach($a as $a){echo $a;}return $a;",
    'unset_cow': b"<?php $a=[1,2,3];$b=$a;unset($b[2],$b[9],$missing);$b[]=7;unset($a[1]);echo count($a),':',$b[3];return $b;",
    'nested_control': b"<?php $i=0;$s=0;while($i<3){$i=$i+1;foreach([1,2,3,4] as $v){if($v===2){continue;}if($v===4){break;}$s=$s+$v;}if($i===2){continue;}echo $i;}return $s;",
    'unset_source': b"<?php $a=[2,3];foreach($a as $v){echo $v;unset($a);}return $v;",
    'unset_reinsert': b"<?php $a=['a'=>1,'b'=>2,'c'=>3];unset($a['b']);$a['b']=4;foreach($a as $k=>$v){echo $k,$v;}return $a;",
    'return_inside': b"<?php foreach([2,3] as $v){return $v;}return 0;",
    'inner_while': b"<?php $s=0;foreach([1,2,3] as $v){$i=0;while($i<4){$i=$i+1;if($i===2){continue;}if($i===4){break;}$s=$s+$v;}echo $s,':';}return $s;",
}
rng=random.Random(710)
for i in range(12):
    n=rng.randrange(3,650); k=rng.randrange(n); mod=rng.randrange(2,8)
    cases[f'generated-{i:02}']=f"<?php $a=[];$i=0;while($i<{n}){{$a[]=$i;$i=$i+1;}}$b=$a;$s=0;foreach($b as $k=>$v){{if($k%{mod}===0){{continue;}}$s=$s+$v;unset($b[{k}]);}}echo $s;return $b;".encode()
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
        rows.append(row);(out/'iteration-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'ITERATION {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={
 'by_reference':(b'<?php foreach([1] as &$v){}',b'compile error'),
 'scalar':(b'<?php foreach(1 as $v){}',b'UnsupportedOperands'),
 'outside_break':(b'<?php break;',b'compile error'),
 'outside_continue':(b'<?php continue;',b'compile error'),
 'multi_level':(b'<?php while(true){break 2;}',b'compile error'),
 'unset_undefined':(b'<?php $a=1;unset($a);return $a;',b'UndefinedSlot'),
 'fuel':(b'<?php foreach([1] as $v){while(true){}}',b'StepLimit'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'ITERATION_REJECTION {name}: PASS (both modes)',flush=True)
print('ITERATION_DIFFERENTIAL_EXECUTIONS: 48')
print('ITERATION_REJECTION_EXECUTIONS: 14')
print('NATIVE_ITERATION: PASS')
