#!/usr/bin/env python3
"""Exact stdout/return comparison for named-arguments values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'named-arguments'; work.mkdir()
cases = {'forward': b'<?php return F(b:7,a:3);function f($a,$b){return $a*10+$b;}', 'skip_optional': b'<?php function f($a=1,$b=2,$c=3){return $a*100+$b*10+$c;}return f(c:9);', 'mixed': b'<?php function f($a,$b=2,$c=3){return $a*100+$b*10+$c;}return f(7,c:9);', 'case_sensitive': b'<?php function f($a,$A){return $a*10+$A;}return f(A:8,a:2);', 'order': b'<?php function g($x){echo $x;return $x;}function f($a,$b){return $a*10+$b;}return f(b:g(2),a:g(1));', 'byref': b'<?php function f(&$a,$b=2){$a+=$b;}$x=3;f(b:9,a:$x);return $x;', 'property': b'<?php function f(&$x,$n=2){$x+=$n;}$o=new stdClass();$o->x=3;f(n:7,x:$o->x);return $o->x;', 'alias_twice': b'<?php function f(&$a,&$b){$a=9;$b+=2;}$x=1;f(b:$x,a:$x);return $x;', 'byvalue_snapshot': b'<?php function f($a,&$b){$b=9;return $a;}$x=2;$r=f(a:$x,b:$x);return $r*10+$x;', 'arg_effect': b'<?php function g(&$x){$x=8;return 2;}function f(&$a,$b){$a+=$b;}$x=1;f(a:$x,b:g($x));return $x;', 'recursion': b'<?php function f($n,$step=2){if($n<1){return 0;}return 1+f(step:$step,n:$n-$step);}return f(n:12);', 'array_cow': b'<?php function f($a,$x=4){$a[0]=$x;return $a[0];}$a=[1];$b=f(x:8,a:$a);return $a[0]*10+$b;', 'object': b'<?php function f($o,$n=4){$o->x=$n;}$o=new stdClass();f(n:8,o:$o);return $o->x;', 'null_override': b'<?php function f($a=1,$b=2){return [$a,$b];}return f(b:null);', 'binary_default': b"<?php function f($a='x',$b='z'){return $a.$b;}return f(b:'q');", 'nested_ternary': b'<?php function f($a,$b=4){return $a*10+$b;}return f(b:f(a:1),a:true?2:3);', 'generated-00': b'<?php function f($a,$b=2,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;', 'generated-01': b'<?php function f($a,$b=3,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;', 'generated-02': b'<?php function f($a,$b=4,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;', 'generated-03': b'<?php function f($a,$b=5,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;', 'generated-04': b'<?php function f($a,$b=6,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;', 'generated-05': b'<?php function f($a,$b=7,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;', 'generated-06': b'<?php function f($a,$b=8,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;', 'generated-07': b'<?php function f($a,$b=9,$c=3){return $a*$b+$c;}$s=0;for($i=0;$i<30;$i++){$s+=f(c:4,a:$i);}return $s;'}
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
        rows.append(row);(out/'named-arguments-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'NAMED_ARGUMENTS {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 24');sys.exit(0)
negative={'unknown': (b'<?php function f($a=1){} f(b:2);', b'compile error'), 'duplicate': (b'<?php function f($a){} f(a:1,a:2);', b'compile error'), 'positional_duplicate': (b'<?php function f($a,$b){} f(1,a:2);', b'compile error'), 'positional_after_named': (b'<?php function f($a,$b){} f(b:2,1);', b'compile error'), 'missing': (b'<?php function f($a,$b=1){} f(b:2);', b'compile error'), 'wrong_case': (b'<?php function f($a=1){} f(A:2);', b'compile error'), 'reference_literal': (b'<?php function f(&$a){} f(a:2);', b'compile error'), 'unknown_function': (b'<?php f(a:2);', b'compile error')}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'NAMED_ARGUMENTS_REJECTION {name}: PASS (both modes)',flush=True)
print('NAMED_ARGUMENTS_DIFFERENTIAL_EXECUTIONS: 48')
print('NAMED_ARGUMENTS_REJECTION_EXECUTIONS: 16')
print('NATIVE_NAMED_ARGUMENTS: PASS')
