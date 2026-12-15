#!/usr/bin/env python3
"""Directional stdClass comparison, with independently specified expected results."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'object-comparison';work.mkdir()
def typed(v):return ('boolean:'+str(int(v)) if isinstance(v,bool) else 'integer:'+str(v)).encode()+b'\n'
init='$a=new stdClass();$b=new stdClass();'
pairs=[
 ('empty', '',0,0),
 ('count','$a->x=100;$b->x=1;$b->y=2;',-1,1),
 ('equal','$a->x=1;$b->x=1;',0,0),
 ('order','$a->x=1;$a->y=2;$b->y=2;$b->x=1;',0,0),
 ('missing','$a->x=null;$b->y=null;',1,1),
 ('opposite_less','$a->x=1;$a->y=2;$b->y=1;$b->x=2;',-1,-1),
 ('opposite_greater','$a->x=2;$a->y=1;$b->y=2;$b->x=1;',1,1),
 ('numeric_string','$a->x="02";$b->x=2;',0,0),
 ('nested_arrays','$a->x=[1,2];$b->x=["1",2.0];',0,0),
 ('nested_objects','$c=new stdClass();$d=new stdClass();$c->x=1;$d->x=2;$a->x=$c;$b->x=$d;',-1,1),
 ('array_object_graph','$c=new stdClass();$d=new stdClass();$c->x=1;$d->x="1";$a->x=[$c];$b->x=[$d];',0,0),
 ('alias','$a->x=1;$r=&$a->x;$r=2;$b->x=2;',0,0),
 ('nan','$a->x=(-1)**0.5;$b->x=(-1)**0.5;',1,1),
 ('shared_nan','$a->x=(-1)**0.5;$b=$a;',0,0),
 ('self_cycle','$a->x=$a;$b=$a;',0,0),
 ('shared_cyclic_child','$c=new stdClass();$c->x=$c;$a->x=$c;$b->x=$c;',0,0),
 ('unset','$a->x=1;$a->y=2;unset($a->x);$b->y=2;',0,0),
 ('bool_true','$b=true;',0,0),('bool_false','$b=false;',1,-1),('null','$b=null;',1,-1),
 ('text','$b="1";',1,-1),('binary_text','$b="\\x00\\xff";',1,-1),('array','$b=[];',1,-1),
]
ops=['==','!=','<>','<','<=','>','>=','<=>']
cases={}
for name,body,ab,ba in pairs:
    for suffix,l,r,n,rev in [('ab','$a','$b',ab,ba),('ba','$b','$a',ba,ab)]:
        for i,(op,v) in enumerate(zip(ops,[n==0,n!=0,n!=0,n<0,n<=0,rev<0,rev<=0,n])):
            cases[f'{name}_{suffix}_{i}']=('<?php '+init+body+'return '+l+op+r+';',v,b'')
cases.update({
 'identity_distinct':('<?php '+init+'return $a==$b && $a!==$b;',True,b''),
 'arrays_objects':('<?php '+init+'$a->x=1;$b->x="1";return [$a]==[$b] && [$a]!==[$b];',True,b''),
 'call':('<?php function f($a,$b){return $a==$b;}'+init+'return f($a,$b);',True,b''),
 'mutation':('<?php '+init+'$a->x=1;$b->x=1;$old=$a==$b;$a->x=2;return $old && $a!=$b;',True,b''),
 'lazy':('<?php '+init+'return false && $a==1;',False,b''),
 'shared_reference':('<?php '+init+'$x=1;$a->x=0;$b->x=0;$r=&$a->x;$b->x=3;$r=3;return $a==$b;',True,b''),
})
cases['float_text']=('<?php $a=new stdClass();$b=new stdClass();$a->x=1.0;$b->x="word";return $a==$b;',False,b'')
negative={
 'numeric':(init+'return $a==1;','UnsupportedValue'),
 'nested_numeric':(init+'$a->x=$b;$b->x=1;return $a==$b;','UnsupportedValue'),
 'recursive':(init+'$a->x=$a;$b->x=$b;return $a==$b;','ResourceLimit'),
 'depth':(init+'for($i=0;$i<33;$i++){$x=new stdClass();$y=new stdClass();$x->x=$a;$y->x=$b;$a=$x;$b=$y;}return $a==$b;','ResourceLimit'),
 'cumulative':(init+'$s="x";for($i=0;$i<20;$i++){$s.=$s;}$a->x=$s;$b->x=$s;for($i=0;$i<35;$i++){$v=$a==$b;}return 1;','ResourceLimit'),
 'mixed_budget':(init+'$s="x";for($i=0;$i<20;$i++){$s.=$s;}$a->x=$s;$b->x=$s;$x=[$s];$y=[$s];for($i=0;$i<24;$i++){$v=$a==$b;$w=$x===$y;}return 1;','ResourceLimit'),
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
            (out/'object-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('OBJECT_COMPARISON',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'object-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('OBJECT_COMPARISON_REJECTION',name,'PASS (both modes)',flush=True)
print('OBJECT_COMPARISON_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('OBJECT_COMPARISON_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_OBJECT_COMPARISON: PASS')
