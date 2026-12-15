#!/usr/bin/env python3
"""PHP array loose comparison, with independent directional expectations."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'array-comparison';work.mkdir()
def typed(v):return ('boolean:'+str(int(v)) if isinstance(v,bool) else 'integer:'+str(v)).encode()+b'\n'
# Explicit expected result in BOTH directions, rather than assuming antisymmetry.
pairs=[
 ('empty','[]','[]',0,0),('length','[100]','[1,2]',-1,1),
 ('packed','[1,2]','[1,2]',0,0),('value','[1,3]','[1,2]',1,-1),
 ('order','["x"=>1,"y"=>2]','["y"=>2,"x"=>1]',0,0),
 ('opposite_greater','["x"=>2,"y"=>1]','["y"=>2,"x"=>1]',1,1),
 ('opposite_less','["x"=>1,"y"=>2]','["y"=>1,"x"=>2]',-1,-1),
 ('missing','["x"=>1]','["y"=>1]',1,1),('missing_int','[3=>1]','[4=>1]',1,1),
 ('normalized','["1"=>2]','[1=>2]',0,0),('distinct_key','["01"=>2]','[1=>2]',1,1),
 ('numeric','[2]','["02"]',0,0),('number_type','[2]','[2.0]',0,0),
 ('numeric_order','["2"]','["10"]',-1,1),('truth','[false]','["0"]',0,0),
 ('null_value','[null]','[0]',0,0),('null_text','[null]','["0"]',-1,1),
 ('nested','[["x"=>1,"y"=>2]]','[["y"=>2,"x"=>1]]',0,0),
 ('nested_diff','[[1,2]]','[[1,3]]',-1,1),('nested_missing','[[1=>2]]','[[2=>2]]',1,1),
 ('nested_truth','[[]]','[false]',0,0),('nested_numeric','[[1]]','[2]',1,-1),
 ('binary_key','["\\x00\\xff"=>1]','["\\x00\\xff"=>1]',0,0),
 ('binary_value','["\\xff"]','["\\x80"]',1,-1),
 ('negative_keys','[-3=>1,-1=>2]','[-1=>2,-3=>1]',0,0),
 ('float_nan','[(-1)**0.5]','[(-1)**0.5]',1,1),('float_nan_zero','[(-1)**0.5]','[0]',1,1),
 ('float_inf','[2**1024]','[2**1024]',0,0),('float_zero','[-0.0]','[0.0]',0,0),
 ('empty_bool','[]','false',0,0),('nonempty_bool','[0]','true',0,0),
 ('empty_true','[]','true',-1,1),('nonempty_false','[0]','false',1,-1),
 ('empty_null','[]','null',0,0),('nonempty_null','[null]','null',1,-1),
 ('empty_int','[]','0',1,-1),('nonempty_int','[1]','999',1,-1),
 ('empty_string','[]','""',1,-1),('array_text','[1]','"1"',1,-1),('array_float','[]','2.0',1,-1),
]
ops=['==','!=','<>','<','<=','>','>=','<=>']
cases={}
for name,a,b,ab,ba in pairs:
    for suffix,left,right,ordr,rev in [('ab',a,b,ab,ba),('ba',b,a,ba,ab)]:
        wanted=[ordr==0,ordr!=0,ordr!=0,ordr<0,ordr<=0,rev<0,rev<=0,ordr]
        for i,(op,value) in enumerate(zip(ops,wanted)):
            cases[f'{name}_{suffix}_{i}']=(f'<?php $a={left};$b={right};return $a {op} $b;',value,b'')
cases.update({
 'shared_nan':('<?php $a=[(-1)**0.5];$b=$a;return $a==$b && $a<=$b && $a>=$b;',True,b''),
 'union_nan':('<?php $a=[(-1)**0.5];$b=$a+[];return $a!=$b && !($a<$b) && !($a>$b);',True,b''),
 'nested_shared_nan':('<?php $a=[(-1)**0.5];$b=[$a];$c=[$a];return $b==$c;',True,b''),
 'cow':('<?php $a=[1,2];$b=$a;$b[1]=3;return $a<$b && $a!=$b;',True,b''),
 'strict_separate':('<?php $a=["a"=>1,"b"=>2];$b=["b"=>2,"a"=>1];return $a==$b && $a!==$b;',True,b''),
 'function':('<?php function f($a,$b){return $a<=>$b;}return f([1],[2]);',-1,b''),
 'alias':('<?php $a=[1];$r=&$a;$r[0]=2;return $a==["2"];',True,b''),
 'property':('<?php $o=new stdClass();$o->a=[1];return $o->a==[1.0];',True,b''),
 'call_once':('<?php function f($x){echo $x;return [$x];}return f(1)<f(2);',True,b'12'),
 'lazy':('<?php return false && ([1.0]==["word"]);',False,b''),
 'promotion':('<?php $a=[1,2];$a[9]=8;unset($a[9]);return $a==[1,2];',True,b''),
 'missing_null':('<?php return ["x"=>null]!=["y"=>null];',True,b''),
 'shared_object':('<?php $o=new stdClass();$a=[$o];$b=$a;return $a==$b;',True,b''),
})
cases['array_object']=('<?php $o=new stdClass();return []==$o;',False,b'')
cases['nested_object']=('<?php $o=new stdClass();$p=new stdClass();return [$o]==[$p];',True,b'')
cases['nested_float_text']=('<?php return [1.0]==["word"];',False,b'')
negative={
 'nested_object_numeric':('$o=new stdClass();return [$o]==[1];','UnsupportedValue'),
 'undefined':('return []==$missing;','UndefinedSlot'),
 'dag':('$a=[1];$b=[1];for($i=0;$i<22;$i++){$a=[$a,$a];$b=[$b,$b];}return $a==$b;','ResourceLimit'),
 'bytes':('$s="x";for($i=0;$i<20;$i++){$s.=$s;}$a=[$s,$s,$s];$b=[$s,$s,$s];return $a==$b;','ResourceLimit'),
 'cumulative':('$s="x";for($i=0;$i<20;$i++){$s.=$s;}$a=[$s];$b=[$s];for($i=0;$i<35;$i++){$c=$a==$b;}return 1;','ResourceLimit'),
 'cumulative_frames':('function f($a,$b){return $a==$b;}$s="x";for($i=0;$i<20;$i++){$s.=$s;}$a=[$s];$b=[$s];for($i=0;$i<35;$i++){$c=f($a,$b);}return 1;','ResourceLimit'),
 'mixed_budget':('$s="x";for($i=0;$i<20;$i++){$s.=$s;}$a=[$s];$b=[$s];for($i=0;$i<24;$i++){$c=$a===$b;$d=$a==$b;}return 1;','ResourceLimit'),
}
rows=[]
for name,(src,value,stdout) in cases.items():
    path=work/(name+'.php');path.write_text(src);expected=typed(value)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr,stdout,expected))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:
            (out/'array-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('ARRAY_COMPARISON',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'array-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('ARRAY_COMPARISON_REJECTION',name,'PASS (both modes)',flush=True)
print('ARRAY_COMPARISON_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('ARRAY_COMPARISON_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_ARRAY_COMPARISON: PASS')
