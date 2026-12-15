#!/usr/bin/env python3
"""Exact stdout/return comparison for quiet reads and presence."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'presence'; work.mkdir()
cases = {'undefined': b'<?php return $x??7;',
 'null': b'<?php $x=null;return $x??8;',
 'false_zero': b'<?php return (false??9)===false && (0??9)===0 ?1:0;',
 'empty_string': b"<?php return (''??9)==='' ?1:0;",
 'isset_values': b"<?php $a=false;$b=0;$c='';$d=[];return isset($a,$b,$c,$d)?1:"
                 b'0;',
 'isset_null': b'<?php $a=null;return isset($a)||isset($b)?0:1;',
 'empty_values': b"<?php $a='0';$b=[];$c=false;return empty($a)&&empty($b)&&emp"
                 b'ty($c)&&empty($d)?1:0;',
 'empty_nonempty': b"<?php $a='00';$b=[0];return !empty($a)&&!empty($b)&&!emp"
                   b'ty(7)?1:0;',
 'array_present': b"<?php $a=['x'=>[0]];return isset($a['x'][0])&&($a['x'][0"
                  b']??9)===0?1:0;',
 'array_absent': b"<?php $a=[];return $a['x'][0]??7;",
 'array_null': b"<?php $a=['x'=>null];return !isset($a['x'])&&empty($a['x'][0"
               b'])?1:0;',
 'array_root_missing': b'<?php return $a[0][1]??5;',
 'property_present': b'<?php $o=new stdClass();$o->x=0;return isset($o->x)&&emp'
                     b'ty($o->x)?1:0;',
 'property_missing': b'<?php $o=new stdClass();return $o->x->y??6;',
 'mixed_path': b'<?php $o=new stdClass();$p=new stdClass();$p->x=3;$o->a=[$p]'
               b';return $o->a[0]->x??9;',
 'alias': b'<?php $x=null;$r=&$x;$a=isset($r);$x=4;return !$a&&isset($r)?($r'
          b'??9):0;',
 'property_alias': b'<?php $o=new stdClass();$x=null;$o->x=&$x;$x=8;return $o'
                   b'->x??9;',
 'lazy_rhs': b'<?php $x=5;return $x??(1/0);',
 'lazy_isset': b"<?php function f(){echo 'bad';return 0;}$a=[];return isset($"
               b'x,$a[f()])?0:1;',
 'key_effects': b"<?php function k(){echo 'K';return 0;}$a=[];return $a[k()][k"
                b'()]??7;',
 'right_assoc': b'<?php $x=null;return $x??$y??9;',
 'precedence': b'<?php return null??true?7:8;',
 'parentheses': b'<?php $a=[];return ($a[0])??6;',
 'cow': b'<?php $a=[1];$b=$a??[];$b[0]=7;return $a[0]*10+$b[0];'}
assert len(cases)==24
expected={'undefined': (b'7', b''),
 'null': (b'8', b''),
 'false_zero': (b'1', b''),
 'empty_string': (b'1', b''),
 'isset_values': (b'1', b''),
 'isset_null': (b'1', b''),
 'empty_values': (b'1', b''),
 'empty_nonempty': (b'1', b''),
 'array_present': (b'1', b''),
 'array_absent': (b'7', b''),
 'array_null': (b'1', b''),
 'array_root_missing': (b'5', b''),
 'property_present': (b'1', b''),
 'property_missing': (b'6', b''),
 'mixed_path': (b'3', b''),
 'alias': (b'4', b''),
 'property_alias': (b'8', b''),
 'lazy_rhs': (b'5', b''),
 'lazy_isset': (b'1', b''),
 'key_effects': (b'7', b'KK'),
 'right_assoc': (b'9', b''),
 'precedence': (b'7', b''),
 'parentheses': (b'6', b''),
 'cow': (b'17', b'')}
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
        rows.append(row);(out/'presence-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'PRESENCE {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24')
negative={'isset_literal': (b'<?php return isset(1);', b'compile error'),
 'isset_expression': (b'<?php $a=1;return isset($a+1);', b'compile error'),
 'isset_empty': (b'<?php return isset();', b'compile error'),
 'empty_missing': (b'<?php return empty();', b'compile error'),
 'coalesce_assign': (b'<?php $a??=;', b'compile error'),
 'ordinary_missing': (b'<?php $a=[];return $a[0];', b'MissingArrayKey'),
 'computed_missing': (b'<?php $a=[];return ($a[0]+1)??2;', b'MissingArrayKey'),
 'object_offset': (b'<?php $o=new stdClass();return $o[0]??2;',
                   b'UnsupportedOperands'),
 'string_offset': (b"<?php $s='a';return isset($s['1.0']);",
                   b'UnsupportedOperands'),
 'bad_key': (b'<?php $a=[];return isset($a[[]]);', b'InvalidArrayKey')}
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
    print(f'PRESENCE_REJECTION {name}: PASS (both modes)',flush=True)
if oracle_only: sys.exit(0)
print('PRESENCE_DIFFERENTIAL_EXECUTIONS: 48')
print('PRESENCE_REJECTION_EXECUTIONS: 20')
print('NATIVE_PRESENCE: PASS')
