#!/usr/bin/env python3
"""Repeated calls, ownership and isolation. Same PHP source on both engines."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'element-call-source';work.mkdir()
cases={'direct': ('function f(&$x){$x+=10;}$a=[50,100];f($a[0]);echo $a[0];', '60'), 'after_return_single': ('function f(&$x){$x=11;}$a=[10];f($a[0]);$b=$a;$b[0]=20;echo $a[0],":",$b[0];', '11:20'), 'after_return_active': ('function f(&$x){$x=11;}$a=[10];$r=&$a[0];f($a[0]);$b=$a;$b[0]=20;echo $a[0],":",$b[0],":",$r;', '20:20:20'), 'shared_before_binding': ('function f(&$x){$x=9;}$a=[1];$b=$a;f($b[0]);echo $a[0],":",$b[0];', '1:9'), 'same_element': ('function f(&$x,&$y){$x=5;$y+=3;}$a=[1];f($a[0],$a[0]);echo $a[0];', '8'), 'distinct_elements': ('function f(&$x,&$y){$x=7;$y=8;}$a=[1,2];f($a[0],$a[1]);echo $a[0],":",$a[1];', '7:8'), 'byvalue_snapshot': ('function f($v,&$x){$x=7;return $v;}$a=[1];$v=f($a[0],$a[0]);echo $v,":",$a[0];', '1:7'), 'named_order': ('function f(&$x,$v=2){$x+=$v;}$a=[1];f(v:5,x:$a[0]);echo $a[0];', '6'), 'default_value': ('function f(&$x,$v=2){$x+=$v;}$a=[1];f($a[0]);echo $a[0];', '3'), 'forward_recursive': ('function f(&$x,$n){if($n>0){$x++;f($x,$n-1);}}$a=[1];f($a[0],12);echo $a[0];', '13'), 'mutual_recursion': ('function f(&$x,$n){if($n>0){$x++;g($x,$n-1);}}function g(&$x,$n){f($x,$n);}$a=[1];f($a[0],6);echo $a[0];', '7'), 'rebind_local': ('function f(&$x){$y=9;$x=&$y;$x++;}$a=[1];f($a[0]);$b=$a;$b[0]=8;echo $a[0],":",$b[0];', '1:8'), 'unset_local': ('function f(&$x){unset($x);$x=9;}$a=[1];f($a[0]);$b=$a;$b[0]=8;echo $a[0],":",$b[0];', '1:8'), 'return_snapshot': ('function f(&$x){$x=7;return $x;}$a=[1];$v=f($a[0]);$v=8;echo $a[0],":",$v;', '7:8'), 'binary': ('function f(&$x,$s){$x.=$s;return $x;}$a=["ab"];echo f($a[0],"cd"),":",$a[0];', 'abcd:abcd'), 'missing_key': ('function f(&$x){if($x===null){$x=9;}}$a=[];f($a[3]);echo count($a),":",$a[3];', '1:9'), 'key_string': ('function f(&$x){$x++;}$a=["key"=>1];f($a["key"]);echo $a["key"];', '2'), 'nested_argument': ('function f(&$x,$v){$x+=$v;}function g(&$x){$x=8;return 2;}$a=[1];f($a[0],g($a[0]));echo $a[0];', '10'), 'conditional': ('function f(&$x){$x++;}$a=[1,2];for($i=0;$i<10;$i++){if($i%2===0){f($a[0]);}else{f($a[1]);}}echo $a[0],":",$a[1];', '6:7'), 'gc_pressure': ('function f(&$x){$y=1;$z=&$y;$x++;}$a=[1];for($i=0;$i<4200;$i++){f($a[0]);}echo $a[0];', '4201'), 'locals_reset': ('function f(&$x,$flag){if($flag){$local=7;}$x+=isset($local)?7:1;}$a=[1];f($a[0],true);f($a[0],false);echo $a[0];', '9'), 'alias_param': ('function f(&$x){$x++;}$a=[1];$r=&$a[0];f($r);echo $a[0],":",$r;', '2:2'), 'copy_distant': ('function f(&$x){$x++;}$a=[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];f($a[0]);$b=$a;$b[256]=9;$r=&$a[0];$r=7;echo $a[0],":",$b[0],":",$b[256];', '7:1:9'), 'no_call': ('function f(){return 1;}$a=[1];$r=&$a[0];echo $r;', '1')}
cases['foreach_exact_now_admitted']=('function f(&$x){$x++;}$a=[1];f($a[0]);foreach($a as $v){echo $v;}','2')
rows=[]
for name,(body,expected) in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=expected.encode() or a.stderr!=b'integer:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr,expected))
    if not oracle:
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex());rows.append(row)
            (out/'element-call-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
            if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('ELEMENT_CALL_ORACLE' if oracle else 'ELEMENT_CALL_DIFFERENTIAL',name,'PASS',flush=True)
negative={'array_argument': 'function f($x){return 1;}$a=[1];$r=&$a[0];f($a);f(1);', 'root_reference_to_scalar': 'function f(&$x){$x=1;}$a=[1];$r=&$a[0];f($a);', 'nested_array_return': 'function f(&$x){return [[1]];}$a=[1];f($a[0]);', 'array_local': 'function f(&$x){$a=[[1]];$x=&$a[0];}$a=[1];f($a[0]);', 'object_local': 'function f(&$x){$o=new stdClass();}$a=[1];f($a[0]);', 'foreach_structural': 'function f(&$x){$x++;}$a=[1];f($a[0]);foreach($a as $v){f($v);}', 'array_nested': 'function f(&$x){$x++;}$a=[[1]];f($a[0]);', 'array_ref_payload': 'function f(&$x){$x=[1];}$a=[1];f($a[0]);', 'variadic': 'function f(&$x,...$v){$x++;}$a=[1];f($a[0],2);'}
if not oracle:
    for name,body in negative.items():
        p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            if b.returncode!=1 or b.stdout or b'compile error' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
    print('ELEMENT_CALL_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('ELEMENT_CALL_REJECTION_EXECUTIONS:',len(negative)*2)
    print('ELEMENT_CALL_SOURCE_DIFFERENTIAL: PASS')
print('ELEMENT_CALL_ORACLE_CASES:',len(cases))
