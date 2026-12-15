#!/usr/bin/env python3
"""Repeated calls, ownership and isolation. Same PHP source on both engines."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'array-frame-source';work.mkdir()
cases={'local_only': ('function f(){$a=[1];$r=&$a[0];$r++;return $a[0];}echo f();', '2'), 'local_rebind': ('function f(&$x){$a=[1];$x=&$a[0];$x++;return $a[0];}$a=[7];echo f($a[0]),":",$a[0];', '2:7'), 'local_bind_parameter': ('function f(&$x){$a=[0];$a[0]=&$x;$a[0]+=2;} $a=[7];f($a[0]);echo $a[0];', '9'), 'byvalue_plain': ('function f($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];unset($r);echo f($a),":",$a[0];', '9:1'), 'byvalue_active': ('function f($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];echo f($a),":",$a[0],":",$r;', '9:9:9'), 'byvalue_unlinked': ('function f($a){$a[0]=9;return $a[0];}$a=[1];$b=[2];$r=&$b[0];echo f($a),":",$a[0],":",$r;', '9:1:2'), 'local_two_tables': ('function f($a){$b=$a;$r=&$b[0];$r=9;return $a[0]*10+$b[0];}$a=[1];$r=&$a[0];unset($r);echo f($a),":",$a[0];', '19:1'), 'forward_array': ('function f($a){return g($a);}function g($a){$a[0]=9;return $a[0];}$a=[1];$r=&$a[0];unset($r);echo f($a),":",$a[0];', '9:1'), 'recursive_array': ('function f($a,$n){if($n===0){return $a[0];}$a[0]++;return f($a,$n-1);}$a=[1];$r=&$a[0];unset($r);echo f($a,5),":",$a[0];', '6:1'), 'array_literal_argument': ('function f($a){$r=&$a[0];$r++;return $a[0];}echo f([3]);', '4'), 'mixed_params': ('function f($a,&$x){$a[0]=9;$x++;return $a[0];}$a=[1];$b=[2];echo f($a,$b[0]),":",$a[0],":",$b[0];', '9:1:3'), 'named_array': ('function f($a,$n=2){$r=&$a[0];$r+=$n;return $r;}$a=[1];echo f(n:4,a:$a),":",$a[0];', '5:1'), 'local_release': ('function f(&$x){$b=[0];$b[0]=&$x;} $a=[1];f($a[0]);$b=$a;$b[0]=9;echo $a[0],":",$b[0];', '1:9'), 'append_unset': ('function f($a){$r=&$a[0];$a[]=7;unset($a[0]);$r++;return $a[1]+$r;}$a=[1];echo f($a),":",$a[0];', '9:1'), 'branch_array': ('function f($a,$flag){if($flag){$a[0]=9;}else{$a[0]=8;}return $a[0];}$a=[1];$r=&$a[0];unset($r);echo f($a,true),":",f($a,false),":",$a[0];', '9:8:1'), 'local_gc': ('function f($n){$a=[7];$r=&$a[0];unset($r);for($i=0;$i<$n;$i++){$b=[1];$r=&$b[0];unset($b,$r);}return $a[0];}echo f(4200);', '7'), 'arg_snapshot': ('function f($a,&$x){$x=9;return $a[0];}$a=[1];echo f($a,$a[0]),":",$a[0];', '1:9'), 'arg_snapshot_active': ('function f($a,&$x){$x=9;return $a[0];}$a=[1];$r=&$a[0];echo f($a,$a[0]),":",$a[0];', '9:9'), 'local_two_collapse': ('function f($a){$a[2]=9;return $a[0]+$a[1]+$a[2];}$a=[1,2,3];$r=&$a[0];$s=&$a[1];unset($r,$s);echo f($a),":",$a[2];', '12:3'), 'local_linked_copy': ('function f($a){$b=$a;$b[1]=9;return $b[0]+$b[1];}$a=[1,2];$r=&$a[0];echo f($a),":",$a[1];', '10:2')}
rows=[]
for name,(body,expected) in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=expected.encode() or a.stderr!=b'integer:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr,expected))
    if not oracle:
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex());rows.append(row)
            (out/'array-frame-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
            if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('ARRAY_FRAME_ORACLE' if oracle else 'ARRAY_FRAME_DIFFERENTIAL',name,'PASS',flush=True)
negative={'polymorphic': 'function f($x){return 1;}$a=[1];$r=&$a[0];f($a);f(1);', 'root_reference_to_scalar': 'function f(&$x){$x=1;}$a=[1];$r=&$a[0];f($a);', 'mixed_array_return': 'function f($a,$flag){if($flag){return $a;}return 1;}$a=[1];$r=&$a[0];f($a,true);', 'array_to_scalar': 'function f($a){return $a+1;}$a=[1];$r=&$a[0];f($a);', 'scalar_to_array': 'function f($a){return $a[0];}$b=[1];$r=&$b[0];f(1);', 'local_nested': 'function f(){$a=[[1]];$r=&$a[0];}f();', 'local_object': 'function f(){$a=[1];$r=&$a[0];$o=new stdClass();}f();', 'local_root_type_change': 'function f(){$a=[1];$b=&$a;$r=&$a[0];$b=7;}f();', 'local_ambiguous_copy': 'function f(){$a=[1];$r=&$a[0];$b=($c=$a);}f();', 'variadic': 'function f(...$a){$r=&$a[0];}f(1);'}
if not oracle:
    for name,body in negative.items():
        p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            if b.returncode!=1 or b.stdout or b'compile error' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
    print('ARRAY_FRAME_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('ARRAY_FRAME_REJECTION_EXECUTIONS:',len(negative)*2)
    print('ARRAY_FRAME_SOURCE_DIFFERENTIAL: PASS')
print('ARRAY_FRAME_ORACLE_CASES:',len(cases))
