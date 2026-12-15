#!/usr/bin/env python3
"""Repeated calls, ownership and isolation. Same PHP source on both engines."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'frame-storage-source';work.mkdir()
cases={
 'repeat': ('function f($x){return $x*2+1;}$s=0;for($i=0;$i<1000;$i++){$s+=f($i);}echo $s;', '1000000'),
 'different_sizes': ('function a($x){$u=$x+1;$v=$u*2;$w=$v+3;return $w;}function b($x){return $x+1;}$s=0;for($i=0;$i<50;$i++){$s+=a($i)+b($i);}echo $s;', '3975'),
 'locals_reset': ('function f($x){if($x){$v=7;}return isset($v)?$v:0;}echo f(1),":",f(0),":",f(1);', '7:0:7'),
 'nested': ('function a($x){return $x+1;}function b($x){$y=a($x);return a($y);}echo b(10),":",b(20);', '12:22'),
 'recursion': ('function f($n){if($n===0){return 1;}return $n*f($n-1);}echo f(8),":",f(5);', '40320:120'),
 'array_return': ('function f($x){$a=[$x,2];return $a;}$a=f(1);$b=f(3);$b[0]=9;echo $a[0],":",$b[0];', '1:9'),
 'string_return': ('function f($x){return $x."b";}$a=f("a");$b=f("c");$b[0]="z";echo $a,":",$b;', 'ab:zb'),
 'byref_repeat': ('function f(&$x){$x++;}$x=1;$y=10;for($i=0;$i<40;$i++){f($x);f($y);}echo $x,":",$y;', '41:50'),
 'rebind': ('function f(&$x){$y=4;$x=&$y;$x++;}$a=5;$b=6;f($a);f($b);echo $a,":",$b;', '5:6'),
 'gc_pressure': ('function f($i){$o=new stdClass();$o->v=$i;return $o->v;}$s=0;for($i=0;$i<4200;$i++){$s+=f($i);}echo $s;', '8817900'),
 'caller_identity': ('function f($x){$x->v++;return $x->v;}$a=new stdClass();$a->v=1;$b=new stdClass();$b->v=9;echo f($a),":",f($b),":",$a->v,":",$b->v;', '2:10:2:10'),
 'caller_array': ('function f($a){$a[0]++;return $a[0];}$a=[10];echo f($a),":",f($a),":",$a[0];', '11:11:10'),
}
rows=[]
for name,(body,expected) in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=expected.encode() or a.stderr!=b'integer:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr,expected))
    if not oracle:
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex());rows.append(row)
            (out/'frame-storage-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
            if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('FRAME_STORAGE_ORACLE' if oracle else 'FRAME_STORAGE_DIFFERENTIAL',name,'PASS',flush=True)
if not oracle:
    p=work/'reject-stale.php';p.write_text('<?php function f($x){if($x){$v=7;}return $v;}f(1);return f(0);')
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or b'UndefinedSlot' not in b.stderr:raise RuntimeError((mode,b.returncode,b.stdout,b.stderr))
    print('FRAME_STORAGE_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('FRAME_STORAGE_REJECTION_EXECUTIONS: 2')
    print('FRAME_STORAGE_SOURCE_DIFFERENTIAL: PASS')
print('FRAME_STORAGE_ORACLE_CASES:',len(cases))
