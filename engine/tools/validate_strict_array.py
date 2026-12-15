#!/usr/bin/env python3
"""Exact stdout/return comparison for strict array identity."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'strict-array'; work.mkdir()
cases = {'empty': b'<?php return []===[]?1:0;', 'packed': b'<?php return [1,2,3]===[1,2,3]?1:0;', 'length': b'<?php return [1]!==[1,2]?1:0;', 'order': b"<?php return ['a'=>1,'b'=>2]!==['b'=>2,'a'=>1]?1:0;", 'key_type': b"<?php return [1=>7]!==['01'=>7]?1:0;", 'key_normalization': b"<?php return ['1'=>7]===[1=>7]?1:0;", 'values_type': b'<?php return [1]!==[1.0]?1:0;', 'false_type': b'<?php return [false]!==[0]?1:0;', 'nested': b"<?php return [[1],['x'=>[2,3]]] === [[1],['x'=>[2,3]]]?1:0;", 'nested_diff': b'<?php return [[1,2]]!==[[1,3]]?1:0;', 'cow': b'<?php $a=[1,2];$b=$a;$b[1]=3;return $a!==$b?1:0;', 'shared': b'<?php $a=[1,2];$b=$a;return $a===$b?1:0;', 'promotion': b'<?php $a=[1,2];$a[3]=4;unset($a[3]);$b=[1,2];return $a===$b?1:0;', 'object_same': b'<?php $o=new stdClass();$a=[$o];$b=[$o];return $a===$b?1:0;', 'object_distinct': b'<?php $o=new stdClass();$p=new stdClass();$o->x=1;$p->x=1;return [$o]!==[$p]?1:0;', 'object_cycle': b'<?php $o=new stdClass();$o->a=[$o];$a=[$o];$b=[$o];return $a===$b?1:0;', 'array_scalar': b'<?php return []!==null && []!==false && []!==0 ?1:0;', 'array_object': b'<?php $o=new stdClass();return $o!==[] && []!==$o?1:0;', 'alias': b'<?php $a=[1];$r=&$a;$b=[1];$r[]=2;return $a!==$b?1:0;', 'function': b'<?php function f($a,$b){return $a===$b;}return f([1],[1])?1:0;', 'match_array': b'<?php return match([1]){[1]=>2,default=>0};', 'match_order': b"<?php return match(['a'=>1,'b'=>2]){['b'=>2,'a'=>1]=>1,['a'=>1,'b'=>2]=>2,default=>0};", 'binary': b"<?php return ['\x00\xff'=>'\x00\x80']===['\x00\xff'=>'\x00\x80']?1:0;", 'negative_zero': b'<?php return [-0.0]===[0.0]?1:0;'}
cases['loose']=b'<?php return [1]==[1]?1:0;'
assert len(cases)==25
expected={'empty': (b'1', b''), 'packed': (b'1', b''), 'length': (b'1', b''), 'order': (b'1', b''), 'key_type': (b'1', b''), 'key_normalization': (b'1', b''), 'values_type': (b'1', b''), 'false_type': (b'1', b''), 'nested': (b'1', b''), 'nested_diff': (b'1', b''), 'cow': (b'1', b''), 'shared': (b'1', b''), 'promotion': (b'1', b''), 'object_same': (b'1', b''), 'object_distinct': (b'1', b''), 'object_cycle': (b'1', b''), 'array_scalar': (b'1', b''), 'array_object': (b'1', b''), 'alias': (b'1', b''), 'function': (b'1', b''), 'match_array': (b'2', b''), 'match_order': (b'2', b''), 'binary': (b'1', b''), 'negative_zero': (b'1', b'')}
expected['loose']=(b'1',b'')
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
        rows.append(row);(out/'strict-array-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'STRICT_ARRAY {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 25')
negative={'arithmetic': (b'<?php return [1]*[2];', b'UnsupportedValue'), 'reference_elements': (b'<?php $x=1;return [&$x] === [1];', b'compile error'), 'dag_budget': (b'<?php $a=[1];$b=[1];for($i=0;$i<22;$i++){$a=[$a,$a];$b=[$b,$b];}return $a===$b;', b'ResourceLimit'), 'byte_budget': (b"<?php $s='a';for($i=0;$i<20;$i++){$s.=$s;}$a=[$s,$s,$s,$s,$s];$b=[$s,$s,$s,$s,$s];return $a===$b;", b'ResourceLimit'), 'cumulative': (b"<?php $s='a';for($i=0;$i<20;$i++){$s.=$s;}$a=[$s];$b=[$s];for($i=0;$i<70;$i++){$x=$a===$b;}return 1;", b'ResourceLimit')}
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
    print(f'STRICT_ARRAY_REJECTION {name}: PASS (both modes)',flush=True)
if oracle_only: sys.exit(0)
print('STRICT_ARRAY_DIFFERENTIAL_EXECUTIONS: 50')
print('STRICT_ARRAY_REJECTION_EXECUTIONS: 10')
print('NATIVE_STRICT_ARRAY: PASS')
