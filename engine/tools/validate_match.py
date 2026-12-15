#!/usr/bin/env python3
"""Exact stdout/return comparison for match values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'match'; work.mkdir()
cases = {'strict': b"<?php return match(1){'1'=>9,true=>8,1.0=>7,1=>6,default=>0};", 'multi': b'<?php return match(2){1,2,3=>10,default=>0};', 'default_first': b'<?php return match(3){default=>1,3=>9};', 'default_middle': b'<?php return match(4){1=>1,default=>8,3=>3};', 'without_default': b'<?php return match(5){5=>7};', 'default_only': b'<?php return match(5){default=>7,};', 'duplicate_condition': b'<?php return match(2){2=>6,2=>9,default=>0};', 'lazy_conditions': b'<?php return match(2){2,1/0=>7,1/0=>8,default=>1/0};', 'lazy_result': b'<?php return match(2){1=>1/0,2=>8,default=>1/0};', 'subject_once': b'<?php function f(&$x){$x++;return $x;}$x=0;$s=match(f($x)){2=>5,1=>8,default=>9};return $s*10+$x;', 'subject_live': b'<?php function f(&$x){$x=2;return 1;}$x=1;return match($x){f($x)=>10,2=>20,default=>30};', 'condition_order': b'<?php function f($x){echo $x;return $x;}return match(3){f(1),f(2)=>10,f(3),f(4)=>20,default=>f(5)};', 'default_effect': b'<?php function f($x){echo $x;return $x;}return match(3){default=>f(9),f(1)=>10,f(2)=>20};', 'object_identity': b'<?php $o=new stdClass();$p=new stdClass();$a=$o;return match($o){$p=>1,$a=>2,default=>3};', 'array_result': b'<?php $a=[7,8];$b=match(true){true=>$a,default=>[0]};$b[0]=9;return $a[0]*10+$b[0];', 'nested': b'<?php return match(1){1=>match(2){2=>3,default=>4},default=>0}+1;', 'statement': b'<?php function f($x){echo $x;return $x;}match(2){1=>f(1),2=>f(2)};return 9;', 'trailing': b'<?php return match(2){1,2,=>7,default,=>0,};', 'float': b'<?php return match(2.0){2=>1,2.0=>2,default=>0};', 'null': b'<?php return match(null){false=>1,0=>2,null=>3,default=>0};', 'binary': b"<?php return match('\x00\xff'){'x'=>1,'\x00\xff'=>2,default=>0};", 'object_result': b'<?php $o=new stdClass();$o->x=4;$p=match(1){1=>$o};$p->x=8;return $o->x;', 'conditional': b'<?php return match(true){2<3=>8,default=>0}===8?9:0;', 'recursive': b'<?php function f($n){return match($n){0=>1,default=>$n*f($n-1)};}return f(5);'}
assert len(cases)==24
expected={'strict': (b'6', b''), 'multi': (b'10', b''), 'default_first': (b'9', b''), 'default_middle': (b'8', b''), 'without_default': (b'7', b''), 'default_only': (b'7', b''), 'duplicate_condition': (b'6', b''), 'lazy_conditions': (b'7', b''), 'lazy_result': (b'8', b''), 'subject_once': (b'81', b''), 'subject_live': (b'20', b''), 'condition_order': (b'20', b'123'), 'default_effect': (b'9', b'129'), 'object_identity': (b'2', b''), 'array_result': (b'79', b''), 'nested': (b'4', b''), 'statement': (b'9', b'2'), 'trailing': (b'7', b''), 'float': (b'2', b''), 'null': (b'3', b''), 'binary': (b'2', b''), 'object_result': (b'8', b''), 'conditional': (b'9', b''), 'recursive': (b'120', b'')}
rows=[]
for name,src in cases.items():
    p=work/(name+'.php');p.write_bytes(src)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or b'Warning' in a.stdout or b'Warning' in a.stderr: raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    val,stdout=expected[name]
    if a.stdout!=stdout or a.stderr!=b'integer:'+val+b'\n':raise RuntimeError((name,a.stdout,a.stderr,expected[name]))
    if oracle_only: print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        cmd=[str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())]
        b=subprocess.run(cmd,capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
        rows.append(row);(out/'match-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'MATCH {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24')
negative={'duplicate_default': (b'<?php return match(1){default=>1,default=>2};', b'compile error'), 'malformed': (b'<?php return match(1){1:2};', b'compile error'), 'missing_value': (b'<?php return match(1){1=>};', b'compile error'), 'missing_separator': (b'<?php return match(1){1=>2 3=>4};', b'compile error'), 'unhandled_numeric': (b'<?php return match(1){2=>7};', b'UnhandledMatch'), 'unhandled_string': (b"<?php return match('a'){'b'=>7};", b'UnhandledMatch'), 'empty': (b'<?php return match(1){};', b'UnhandledMatch'), 'fuel': (b'<?php while(true){$x=match(1){1=>2};}', b'StepLimit')}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    if marker==b'UnhandledMatch':
        a=subprocess.run([str(php),'-n',str(p.resolve())],capture_output=True,timeout=30)
        if not a.returncode or b'UnhandledMatchError' not in a.stdout+a.stderr: raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle_only: continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'MATCH_REJECTION {name}: PASS (both modes)',flush=True)
if oracle_only: sys.exit(0)
print('MATCH_DIFFERENTIAL_EXECUTIONS: 48')
print('MATCH_REJECTION_EXECUTIONS: 16')
print('NATIVE_MATCH: PASS')
