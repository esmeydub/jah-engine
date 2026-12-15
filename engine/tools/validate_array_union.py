#!/usr/bin/env python3
"""Ordered array union with independent typed expectations, both VM modes."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'array-union';work.mkdir()
def rec(v):
    if v is None:return b'NULL:null\n'
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,float):return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    if isinstance(v,list):v=dict(enumerate(v))
    if isinstance(v,dict):return b'array:'+str(len(v)).encode()+b'\n'+b''.join((b'i:'+str(k).encode() if isinstance(k,int) else b's:'+k.hex().encode())+b'='+rec(x) for k,x in v.items())
    raise TypeError(v)
cases={}
def add(name,src,v,stdout=b''):
    assert name not in cases;cases[name]=('<?php '+src,v,stdout)
# Exact key order and duplicate-key behavior, using independent Python maps.
sets=[('empty','[]',{}),('packed','[1,2]',{0:1,1:2}),('overlap','[1=>9,2=>8]',{1:9,2:8}),('sparse','[8=>3,0=>4]',{8:3,0:4}),('mixed','["x"=>5,2=>6,"01"=>7]',{b'x':5,2:6,b'01':7}),('keys','["1"=>3,"01"=>4,""=>null]',{1:3,b'01':4,b'':None}),('negative','[-3=>4,-1=>8]',{-3:4,-1:8}),('typed','[false=>true,null=>false,"s"=>2.5]',{0:True,b'':False,b's':2.5}),('nested','["x"=>[1,2],4=>["k"=>9]]',{b'x':[1,2],4:{b'k':9}}),('binary','["\\x00\\xff"=>"\\x80",1=>7]',{b'\x00\xff':b'\x80',1:7})]
for an,a,av in sets:
    for bn,b,bv in sets:
        expected=dict(av)
        for k,v in bv.items():expected.setdefault(k,v)
        add(f'{an}_{bn}_plus',f'$a={a};$b={b};$c=$a+$b;return [$a,$b,$c];',[av,bv,expected])
        add(f'{an}_{bn}_assign',f'$a={a};$b={b};$a+=$b;return [$a,$b];',[expected,bv])
add('cow','$a=[1];$b=[1=>2];$c=$a+$b;$c[0]=7;$c[1]=8;return [$a,$b,$c];',[[1],{1:2},[7,8]])
add('nested_cow','$a=[[1]];$b=[1=>[2]];$c=$a+$b;$c[0][0]=9;$c[1][0]=8;return [$a,$b,$c];',[[[1]],{1:[2]},[[9],[8]]])
add('alias','$a=[1];$r=&$a;$r+=[1=>2];return [$a,$r];',[[1,2],[1,2]])
add('byref','function f(&$x){$x+=[1=>2];}$a=[1];f($a);return $a;',[1,2])
add('return','function f($a,$b){return $a+$b;}return f([1],[1=>2]);',[1,2])
add('object_identity','$o=new stdClass();$o->x=1;$a=[$o]+[1=>2];$b=$a[0];$b->x=9;return $o->x;',9)
add('null_collision','return ["x"=>null]+["x"=>9];',{b'x':None})
add('history_left','$a=[1];$a[10]=2;unset($a[10]);$c=$a+[2];$c[]=3;return $c;',{0:1,11:3})
add('history_right','$b=[1];$b[20]=2;unset($b[20]);$c=[]+$b;$c[]=3;return $c;',[1,3])
add('history_inplace','$a=[];$a[10]=2;unset($a[10]);$a+=[1];$a[]=3;return $a;',{0:1,11:3})
add('empty_history_both','$a=[];$a[10]=2;unset($a[10]);$b=[];$b[20]=2;unset($b[20]);$c=$a+$b;$c[]=3;return $c;',{11:3})
add('nan_distinct','$a=[(-1)**0.5];$c=$a+[1];return $a===$c;',False)
add('nan_self','$a=[(-1)**0.5];$c=$a+$a;return $a===$c;',False)
add('nan_empty_right','$a=[(-1)**0.5];$c=$a+[];return $a===$c;',False)
add('nan_empty_left','$a=[(-1)**0.5];$c=[]+$a;return $a===$c;',False)
add('nan_inplace_self','$a=[(-1)**0.5];$b=$a;$a+=$a;return $a===$b;',True)
add('nan_inplace_other','$a=[(-1)**0.5];$b=$a;$a+=[1];return $a===$b;',False)
add('nan_nested','$a=[[(-1)**0.5]];$c=$a+[];return $a===$c;',True)
add('lazy','return false && ([1]+[2]);',False)
add('side_effects','function f($x){echo $x;return [$x];}return f(1)+f(2);',[1],b'12')
add('foreach','$a=["x"=>1,2=>3]+["y"=>4,2=>8];$s=0;foreach($a as $v){$s=$s*10+$v;}return $s;',134)
add('negative_append','$a=[-3=>1]+[-2=>2];$a[]=3;return $a;',{-3:1,-2:2,-1:3})
add('array_weak','return [1]==[1];',True)
negative={
 'array_int':('return [1]+2;','UnsupportedValue'),
 'int_array':('return 2+[1];','UnsupportedValue'),
 'array_object':('$o=new stdClass();return [1]+$o;','UnsupportedValue'),
 'array_sub':('return [1]-[2];','UnsupportedValue'),
 'array_mul':('return [1]*[2];','UnsupportedValue'),
 'undefined':('return $a+[1];','UndefinedSlot'),
 'empty_history':('$a=[];$a[10]=2;unset($a[10]);return $a+[1];','UnsupportedOperands'),
 'cumulative':('$s="x";for($i=0;$i<16;$i++){$s.=$s;}$a=[$s=>1];$b=[$s=>2];for($i=0;$i<600;$i++){$c=$a+$b;}','ResourceLimit'),
 'cumulative_frames':('function f($a,$b){return $a+$b;}$s="x";for($i=0;$i<16;$i++){$s.=$s;}$a=[$s=>1];$b=[$s=>2];for($i=0;$i<600;$i++){$c=f($a,$b);}','ResourceLimit'),
}
rows=[]
for name,(src,v,stdout) in cases.items():
    path=work/(name+'.php');path.write_text(src);expected=rec(v)
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr[:500],stdout,expected[:500]))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        (out/'array-union-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('ARRAY_UNION',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('ARRAY_UNION_REJECTION',name,'PASS (both modes)',flush=True)
print('ARRAY_UNION_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('ARRAY_UNION_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_ARRAY_UNION: PASS')
