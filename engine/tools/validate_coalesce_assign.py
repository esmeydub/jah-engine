#!/usr/bin/env python3
"""Exact stdout/return comparison for coalescing assignment."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'coalesce-assign'; work.mkdir()
cases = {'undefined': b'<?php $a??=7;return $a;',
 'null': b'<?php $a=null;$a??=8;return $a;',
 'false_zero': b'<?php $a=false;$b=0;$a??=9;$b??=9;return $a===false&&$b===0?'
               b'1:0;',
 'empty_string': b"<?php $a='';$a??=9;return $a===''?1:0;",
 'lazy': b'<?php $a=4;$a??=1/0;return $a;',
 'array_missing': b"<?php $a=[];$a['x']??=7;return $a['x'];",
 'array_null': b'<?php $a=[null];$a[0]??=8;return $a[0];',
 'array_present': b'<?php $a=[0];$a[0]??=1/0;return $a[0];',
 'root_missing': b'<?php $a[1]??=5;return $a[1];',
 'nested_missing': b"<?php $a=[];$a[0]['x']??=6;return $a[0]['x'];",
 'nested_present': b'<?php $a=[[false]];$a[0][0]??=1/0;return $a[0][0]===fals'
                   b'e?1:0;',
 'property_missing': b'<?php $o=new stdClass();$o->x??=7;return $o->x;',
 'property_present': b'<?php $o=new stdClass();$o->x=0;$o->x??=1/0;return $o->x'
                     b';',
 'property_array': b"<?php $o=new stdClass();$o->a[0]['x']??=8;return $o->a[0"
                   b"]['x'];",
 'alias': b'<?php $a=null;$r=&$a;$r??=9;return $a;',
 'property_alias': b'<?php $o=new stdClass();$a=null;$o->x=&$a;$o->x??=9;retu'
                   b'rn $a;',
 'array_alias': b'<?php $a=null;$r=&$a;$r[0]??=8;return $a[0];',
 'cow': b'<?php $a=[null];$b=$a;$b[0]??=8;return $a[0]===null?$b[0]:0;',
 'key_once': b"<?php function k(){echo 'K';return 0;}$a=[];$a[k()]??=7;return $"
             b'a[0];',
 'key_live': b'<?php function f(&$k){$k=1;return 9;}$k=0;$a=[];$a[$k]??=f($k);r'
             b'eturn $a[1];',
 'root_live': b'<?php function f(&$a){$a=[10];return 9;}$a=[];$a[0]??=f($a);'
              b'return $a[0];',
 'object_live': b'<?php function f(&$o){$o=new stdClass();return 9;}$o=new std'
                b'Class();$old=$o;$o->x??=f($o);return isset($old->x)?0:$o->x;',
 'for_update': b'<?php $a=null;for($i=0;$i<3;$i++,$a??=7){}return $a;',
 'rhs_coalesce': b'<?php $a??=$b??8;return $a;'}
cases["expression"]=b"<?php return ($a??=1);"
assert len(cases)==25
expected={'undefined': (b'7', b''),
 'null': (b'8', b''),
 'false_zero': (b'1', b''),
 'empty_string': (b'1', b''),
 'lazy': (b'4', b''),
 'array_missing': (b'7', b''),
 'array_null': (b'8', b''),
 'array_present': (b'0', b''),
 'root_missing': (b'5', b''),
 'nested_missing': (b'6', b''),
 'nested_present': (b'1', b''),
 'property_missing': (b'7', b''),
 'property_present': (b'0', b''),
 'property_array': (b'8', b''),
 'alias': (b'9', b''),
 'property_alias': (b'9', b''),
 'array_alias': (b'8', b''),
 'cow': (b'8', b''),
 'key_once': (b'7', b'K'),
 'key_live': (b'9', b''),
 'root_live': (b'9', b''),
 'object_live': (b'9', b''),
 'for_update': (b'7', b''),
 'rhs_coalesce': (b'8', b'')}
expected["expression"]=(b"1",b"")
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
        rows.append(row);(out/'coalesce-assign-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'COALESCE_ASSIGN {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 25')
negative={'missing_rhs': (b'<?php $a??=;', b'compile error'),
 'append': (b'<?php $a[]??=1;', b'compile error'),
 'property_append': (b'<?php $o=new stdClass();$o->a[]??=1;', b'compile error'),
 'object_offset': (b'<?php $o=new stdClass();$o[0]??=1;',
                   b'UnsupportedOperands'),
 'string_offset': (b"<?php $a='a';$a[2]??=1;", b'UnsupportedOperands'),
 'ordinary_missing': (b'<?php $a=[];$a[0]??=$a[1];', b'MissingArrayKey'),
 'bad_key': (b'<?php $a=[];$a[[]]??=1;', b'InvalidArrayKey')}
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
    print(f'COALESCE_ASSIGN_REJECTION {name}: PASS (both modes)',flush=True)
if oracle_only: sys.exit(0)
print('COALESCE_ASSIGN_DIFFERENTIAL_EXECUTIONS: 50')
print('COALESCE_ASSIGN_REJECTION_EXECUTIONS: 14')
print('NATIVE_COALESCE_ASSIGN: PASS')
