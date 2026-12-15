#!/usr/bin/env python3
"""Same PHP source and exact output/return; first flat scalar reference domain."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'element-alias';work.mkdir()
base='$a=['+','.join(['0']*257)+'];$r=&$a[0];'
cases={
 'active':('$a=[10,20,30];$r=&$a[0];$b=$a;$b[0]=50;echo $a[0],":",$b[0],":",$r;','50:50:50'),
 'single':('$a=[10];$r=&$a[0];unset($r);$b=$a;$b[0]=20;echo $a[0],":",$b[0];','10:20'),
 'copy_before_unset':('$a=[10];$r=&$a[0];$b=$a;unset($r);$b[0]=20;echo $a[0],":",$b[0];','10:20'),
 'split_before_unset':('$a=[10,0];$r=&$a[0];$b=$a;$b[1]=1;unset($r);$b[0]=20;echo $a[0],":",$b[0],":",$a[1],":",$b[1];','20:20:0:1'),
 'alias_write':('$a=[10];$r=&$a[0];$r=20;echo $a[0],":",$r;','20:20'),
 'scalar_copy':('$a=[10];$r=&$a[0];$x=$a[0];$y=$r;$r=20;echo $x,":",$y,":",$a[0];','10:10:20'),
 'rebind':('$a=[10];$r=&$a[0];$x=7;$r=&$x;$b=$a;$b[0]=20;echo $a[0],":",$b[0],":",$r;','10:20:7'),
 'second_alias':('$a=[10];$r=&$a[0];$s=&$a[0];unset($r);$b=$a;$b[0]=20;echo $a[0],":",$s;','20:20'),
 'rebind_element':('$a=[10,11];$r=&$a[0];$r=&$a[1];$b=$a;$b[0]=20;$b[1]=30;echo $a[0],":",$b[0],":",$a[1],":",$r;','10:20:30:30'),
 'bind_shared_plain':('$a=[10];$b=$a;$r=&$b[0];$r=20;echo $a[0],":",$b[0];','10:20'),
 'bind_shared_active':('$a=[10];$r=&$a[0];$b=$a;$s=&$b[0];unset($r,$s);$a[0]=20;echo $b[0];','20'),
 'bind_shared_single':('$a=[10];$r=&$a[0];unset($r);$b=$a;$s=&$b[0];$s=20;echo $a[0],":",$b[0];','10:20'),
 'remove_keeps_alias':('$a=[10];$r=&$a[0];unset($a[0]);$a[0]=20;echo $r,":",$a[0];','10:20'),
 'remove_shared':('$a=[10,0];$r=&$a[0];$b=$a;unset($b[0]);$r=20;echo $a[0],":",count($b);','20:1'),
 'unset_missing_splits':('$a=[10];$r=&$a[0];$b=$a;unset($b[9]);unset($r);$a[0]=20;echo $b[0];','20'),
 'table_destroy':('$a=[10,0];$r=&$a[0];$b=$a;$b[1]=1;unset($r,$b);$c=$a;$c[0]=20;echo $a[0],":",$c[0];','10:20'),
 'table_overwrite':('$a=[10,0];$r=&$a[0];$b=$a;$b[1]=1;unset($r);$b=[7];$c=$a;$c[0]=20;echo $a[0],":",$c[0],":",$b[0];','10:20:7'),
 'mixed':('$a=["x"=>10];$r=&$a["x"];$b=$a;$b["x"]=20;echo $a["x"],":",$r;','20:20'),
 'binary_key':('$a=["a\\0b"=>10];$k="a\\0b";$r=&$a[$k];$r=20;echo $a[$k];','20'),
 'missing_key':('$a=[];$r=&$a[4];echo count($a),":",isset($a[4]),":",empty($a[4]),":";$r=3;echo $a[4];','1::1:3'),
 'append':('$a=[10];$r=&$a[0];$b=$a;$b[]=1;unset($r);$b[0]=20;echo $a[0],":",$b[1];','20:1'),
 'insert_other':('$a=[10];$r=&$a[0];unset($r);$b=$a;$b[8]=1;$r=&$a[0];$b[0]=20;echo $a[0],":",$b[0],":",$b[8];','10:20:1'),
 'compound':('$a=[10];$r=&$a[0];$b=$a;$b[0]+=2;$a[0]++;echo $r,":",$b[0];','13:13'),
 'assignment_result':('$a=[10];$r=&$a[0];$x=($a[0]=20);$r=30;echo $x,":",$a[0];','20:30'),
 'scalar_alias_chain':('$a=[10];$r=&$a[0];$s=&$r;$s=20;echo $a[0],":",$r;','20:20'),
 'segment_single':(base+'unset($r);$b=$a;$b[256]=1;$r=&$a[0];$b[0]=20;echo $a[0],":",$r,":",$b[0],":",$b[256];','0:0:20:1'),
 'segment_active':(base+'$b=$a;$b[256]=1;unset($r);$b[0]=20;echo $a[0],":",$b[0],":",$a[256],":",$b[256];','20:20:0:1'),
 'null_presence':('$a=[null];$r=&$a[0];echo isset($a[0]),":",empty($a[0]),":";$r=7;echo isset($a[0]),":",empty($a[0]);',':1:1:'),
 # C01-B01B: preserve the exact historical rejection as a positive differential.
 'function_flat_return_uncalled':('function f(){return [1];}$a=[1];$r=&$a[0];',''),
}
cases['nested_exact_now_admitted']=('$a=[[1]];$r=&$a[0][0];','')
rows=[]
for name,(body,expected) in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=expected.encode() or a.stderr!=b'integer:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr,expected))
    if not oracle:
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex());rows.append(row)
            (out/'element-alias-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
            if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('ELEMENT_ALIAS_ORACLE' if oracle else 'ELEMENT_ALIAS_DIFFERENTIAL',name,'PASS',flush=True)
negative={
 'nested_depth_three':'$a=[[[1]]];$r=&$a[0][0][0];',
 'array_payload':'$a=[[1]];$r=&$a[0];',
 'array_rhs':'$a=[1];$r=&$a[0];$r=[2];',
 'root_type_change':'$a=[1];$b=&$a;$r=&$a[0];$b=7;',
 'self_binding':'$a=[1];$a=&$a[0];',
 'object':'$a=[1];$r=&$a[0];$o=new stdClass();',
 'function_nested_return':'function f(){return [1,[2]];}$a=[1];$r=&$a[0];',
 'function_body':'function f(){$a=[[1]];$r=&$a[0];}',
 'branch_unsafe_type':'$a=[1];$r=&$a[0];if(true){$x=&$r;}else{$x=2;}$x=[3];',
 'loop_unsafe_type':'$a=[1];$r=&$a[0];for($i=0;$i<3;$i++){$a[0]=2;$a=3;}',
 'array_comparison':'$a=[1];$r=&$a[0];echo $a===[1];',
 'return_array':'$a=[1];$r=&$a[0];return $a;',
 'temporary_array_copy':'$a=[1];$r=&$a[0];$b=($c=$a);',
 'destination_array_value':'$a=[1];$x=[1];$a[0]=&$x;',
}
if not oracle:
    rejected=[]
    for name,body in negative.items():
        p=work/('reject-'+name+'.php');p.write_text('<?php '+body+'\n')
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            row=dict(case=name,mode=mode,rust_exit=b.returncode,rust_stdout=b.stdout.hex(),rust_stderr=b.stderr.hex());rejected.append(row)
            (out/'element-alias-rejections.json').write_text(json.dumps(rejected,indent=2)+'\n')
            if b.returncode!=1 or b.stdout or b'compile error' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        print('ELEMENT_ALIAS_REJECTION',name,'PASS (both modes)',flush=True)
    print('ELEMENT_ALIAS_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('ELEMENT_ALIAS_REJECTION_EXECUTIONS:',len(negative)*2)
    print('NATIVE_ELEMENT_ALIAS: PASS (flat and bounded two-dimensional source domain)')
print('ELEMENT_ALIAS_ORACLE_CASES:',len(cases))
