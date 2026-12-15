#!/usr/bin/env python3
"""Exact stdout/return comparison for variadic-arguments values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'variadic-arguments'; work.mkdir()
cases = {'empty': b'<?php function f(...$r){return count($r);}return f();', 'positional': b'<?php function f(...$r){return $r[0]*10+$r[1];}return f(3,7);', 'fixed': b'<?php function f($a,...$r){return $a*100+$r[0]*10+$r[1];}return f(2,3,4);', 'default': b'<?php function f($a=5,...$r){return $a*10+count($r);}return f();', 'named': b"<?php function f($a=5,...$r){return $a*100+$r['x']*10+$r['y'];}return f(y:3,x:7);", 'mixed': b"<?php function f($a,...$r){return $a*100+$r[0]*10+$r['x'];}return f(2,7,x:3);", 'own_name': b"<?php function f(...$r){return $r['r'];}return f(r:9);", 'order': b"<?php function g($x){echo $x;return $x;}function f($a,...$r){return $a*10+$r['x'];}return f(x:g(2),a:g(1));", 'byref_fixed': b'<?php function f(&$a,...$r){$a+=$r[0];}$x=3;f( $x,7);return $x;', 'snapshot': b'<?php function g(&$x){$x=9;return 1;}function f(...$r){return $r[0]*10+$r[1];}$x=3;return f($x,g($x));', 'cow': b'<?php function f(...$r){$r[0][0]=9;return $r[0][0];}$a=[3];$b=f($a);return $a[0]*10+$b;', 'object': b'<?php function f(...$r){$o=$r[0];$o->x=8;}$o=new stdClass();$o->x=3;f($o);return $o->x;', 'forward': b'<?php return F(2,3);function f(...$r){return $r[0]*10+$r[1];}', 'recursion': b'<?php function f($n,...$r){if($n===0){return $r[0];}return f($n-1,$r[0]+1);}return f(5,2);', 'fresh': b'<?php function f(...$r){$r[]=4;return count($r);}$s=0;for($i=0;$i<5;$i++){$s+=f(1);}return $s;', 'ordered_keys': b'<?php function f(...$r){$s=0;foreach($r as $k=>$v){$s=$s*10+$v;echo $k;}return $s;}return f(2,4,b:6,a:8);', 'generated-00': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:1,z:2);", 'generated-01': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:2,z:2);", 'generated-02': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:3,z:2);", 'generated-03': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:4,z:2);", 'generated-04': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:5,z:2);", 'generated-05': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:6,z:2);", 'generated-06': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:7,z:2);", 'generated-07': b"<?php function f($a=3,...$r){return $a*count($r)+$r['x'];}return f(x:8,z:2);"}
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
        rows.append(row);(out/'variadic-arguments-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'VARIADIC_ARGUMENTS {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={'byref_variadic': (b'<?php function f(&...$r){}', b'compile error'), 'not_last': (b'<?php function f(...$r,$x){}', b'compile error'), 'default': (b'<?php function f(...$r=1){}', b'compile error'), 'duplicate_extra': (b'<?php function f(...$r){} f(x:1,x:2);', b'compile error'), 'positional_after_named': (b'<?php function f(...$r){} f(x:1,2);', b'compile error'), 'missing_fixed': (b'<?php function f($a,...$r){} f(x:2);', b'compile error'), 'unpack': (b'<?php function f(...$r){} $a=[1];f(...$a);', b'compile error'), 'too_many': (b'<?php function f(...$r){} f(1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1);', b'compile error'), 'duplicate_param': (b'<?php function f($r,...$r){}', b'compile error')}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'VARIADIC_ARGUMENTS_REJECTION {name}: PASS (both modes)',flush=True)
print('VARIADIC_ARGUMENTS_DIFFERENTIAL_EXECUTIONS: 48')
print('VARIADIC_ARGUMENTS_REJECTION_EXECUTIONS: 18')
print('NATIVE_VARIADIC_ARGUMENTS: PASS')
