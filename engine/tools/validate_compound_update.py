#!/usr/bin/env python3
"""Typed compound lvalue update contracts; every positive case has an independent expectation."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'compound-update';work.mkdir()
def rec(v):
    if v is None:return b'NULL:null\n'
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,float):return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    if isinstance(v,list):return b'array:'+str(len(v)).encode()+b'\n'+b''.join(b'i:'+str(i).encode()+b'='+rec(x) for i,x in enumerate(v))
    raise TypeError(v)
cases={}
def add(name,src,v,stdout=b''):
    assert name not in cases;cases[name]=('<?php '+src,v,stdout)
targets=[('array', '$a=[{v}];', '$a[0]'),('nested','$a=[[{v}]];','$a[0][0]'),('property','$o=new stdClass();$o->v={v};','$o->v'),('property_array','$o=new stdClass();$o->v=[[{v}]];','$o->v[0][0]'),('mixed','$a=["key"=>{v}];','$a["key"]')]
values=[('zero','0',0,1,-1),('negative','-7',-7,-6,-8),('max','9223372036854775807',2**63-1,float(2**63),2**63-2),('min','(-9223372036854775807-1)',-2**63,-2**63+1,float(-2**63-1)),('float','2.5',2.5,3.5,1.5),('negative_zero','-0.0',-0.0,1.0,-1.0),('numeric','"002"',b'002',3,1),('decimal','"2.0"',b'2.0',3.0,1.0),('exponent','"1e2"',b'1e2',101.0,99.0),('str_min','"-9223372036854775808"',b'-9223372036854775808',-2**63+1,float(-2**63-1)),('str_max','"9223372036854775807"',b'9223372036854775807',float(2**63),2**63-2),('carry','"Z9"',b'Z9',b'AA0',None),('carry_lower','"zz"',b'zz',b'aaa',None),('null','null',None,1,None)]
for tn,setup,target in targets:
    for vn,lit,old,new,dec in values:
        for op,result in [('++',new),('--',dec)]:
            if result is None:continue
            for pre in (False,True):
                expr=op+target if pre else target+op
                add(f'{tn}_{vn}_{op}_{pre}',setup.format(v=lit)+f'$b={expr};return [$b,{target}];',[result if pre else old,result])
add('array_statement','$a=[1];$a[0]++;++$a[0];$a[0]--;--$a[0];return $a;',[1])
add('property_statement','$o=new stdClass();$o->v="z";$o->v++;++$o->v;return $o->v;',b'ab')
add('nested_statement','$a=[["2"]];$a[0][0]++;--$a[0][0];return $a;',[[2]])
add('property_array_statement','$o=new stdClass();$o->v=["z"];$o->v[0]++;return $o->v;',[b'aa'])
add('array_cow','$a=["Z9"];$b=$a;$c=$a[0]++;return [$a,$b,$c];',[[b'AA0'],[b'Z9'],b'Z9'])
add('nested_cow','$a=[["Z9"]];$b=$a;$c=++$a[0][0];return [$a,$b,$c];',[[[b'AA0']],[[b'Z9']],b'AA0'])
add('alias_root','$a=[1];$r=&$a;$b=$r[0]++;return [$a,$r,$b];',[[2],[2],1])
add('object_identity','$o=new stdClass();$o->v=1;$p=$o;$b=$p->v++;return [$o->v,$p->v,$b];',[2,2,1])
add('property_alias','$o=new stdClass();$o->v="z";$r=&$o->v;$b=$o->v++;return [$r,$b];',[b'aa',b'z'])
add('property_bound','$o=new stdClass();$r=1;$o->v=&$r;$b=++$o->v;return [$r,$b];',[2,2])
add('property_array_alias','$o=new stdClass();$o->v=[1];$r=&$o->v;$b=++$o->v[0];return [$r,$b];',[[2],2])
add('index_once','$a=[10,20];$i=0;$b=$a[$i++]++;return [$i,$b,$a];',[1,10,[11,20]])
add('index_pre','$a=[10,20];$i=0;$b=++$a[++$i];return [$i,$b,$a];',[1,21,[10,21]])
add('index_call','function f(&$i){$i++;return 0;}$i=0;$a=[10];$b=$a[f($i)]++;return [$i,$b,$a];',[1,10,[11]])
add('index_call_root','function f(&$a){$a=[9];return 0;}$a=[1];$b=$a[f($a)]++;return [$b,$a];',[9,[10]])
add('property_index_call_root','function f(&$o){$o=new stdClass();$o->v=[9];return 0;}$o=new stdClass();$o->v=[1];$p=$o;$b=$o->v[f($o)]++;return [$b,$o->v,$p->v];',[9,[10],[1]])
add('live_key','$a=[[1,2],[3,4]];$i=0;$b=$a[$i][$i++]++;return [$a,$i,$b];',[[[1,2],[4,4]],1,3])
add('snapshot_key','$a=[[1,2],[3,4]];$i=0;$b=$a[$i++][$i]++;return [$a,$i,$b];',[[[1,3],[3,4]],1,2])
add('property_index_once','$o=new stdClass();$o->v=[10,20];$i=0;$b=$o->v[$i++]++;return [$i,$b,$o->v];',[1,10,[11,20]])
add('two_updates','$a=[1];return ++$a[0] + ++$a[0];',5)
add('post_pow','$a=[2];return $a[0]++**2;',4)
add('pre_pow','$a=[2];return ++$a[0]**2;',9)
add('unary','$a=[2];return -$a[0]++;',-2)
add('lazy','$a=[1];$b=false && ++$a[0];return [$a,$b];',[[1],False])
add('coalesce','$a=[null];$b=$a[0]++ ?? 7;return [$a,$b];',[[1],7])
add('empty','$a=[0];$b=empty($a[0]++);return [$a,$b];',[[1],True])
add('match','$a=[1];$b=match($a[0]++){1=>++$a[0],default=>0};return [$a,$b];',[[3],3])
add('for_clause','$a=[0];$o=new stdClass();$o->v=0;for($i=0;$i<3;$i++,$a[0]++,++$o->v){}return [$a,$o->v];',[[3],3])
add('for_init','$a=[0];for(++$a[0];$a[0]<3;$a[0]++){}return $a;',[3])
add('while','$a=[0];$s=0;while($a[0]++<3){$s+=$a[0];}return [$a,$s];',[[4],6])
add('byref_call','function f(&$a){return $a[0]++;}$a=[1];$b=f($a);return [$a,$b];',[[2],1])
add('byvalue_call','function f($a){return ++$a[0];}$a=[1];$b=f($a);return [$a,$b];',[[1],2])
add('mixed_key','$a=["k"=>5];$k="k";$b=$a[$k]++;return [$b,$a["k"]];',[5,6])
add('bool_key','$a=[10,20];$b=++$a[true];return [$b,$a];',[21,[10,21]])
add('self_assignment','$a=["002"];$a[0]=$a[0]++;return $a;',[b'002'])
add('large_cow','$a=[["'+'z'*4096+'"]];$b=$a;$c=$a[0][0]++;return [$b,$a,$c];',[[[b'z'*4096]],[[b'a'*4097]],b'z'*4096])
negative={
 'append':('$a=[1];$a[]++;','compile error'),
 'append_prefix':('$a=[1];++$a[];','compile error'),
 'append_intermediate':('$a=[[1]];return $a[][0]++;','compile error'),
 'dynamic_property':('$o=new stdClass();$k="x";return $o->$k++;','compile error'),
 'multiple_properties':('$o=new stdClass();return ++$o->v->x;','compile error'),
 'object_in_array':('$a=[];return $a[0]->v++;','compile error'),
 'chained':('$a=[1];return ++$a[0]++;','compile error'),
 'literal':('return [1][0]++;','compile error'),
 'byref_result':('function f(&$a){}$a=[1];f($a[0]++);','compile error'),
 'isset_update':('$a=[1];return isset($a[0]++);','compile error'),
 'missing_key':('$a=[];return $a[0]++;','MissingArrayKey'),
 'missing_property':('$o=new stdClass();return $o->v++;','MissingProperty'),
 'missing_nested':('$a=[[]];return ++$a[0][0];','MissingArrayKey'),
 'undefined_root':('return $a[0]++;','UndefinedSlot'),
 'quiet_not_update':('$a=[];return $a[0]++ ?? 3;','MissingArrayKey'),
 'bool':('$a=[true];return ++$a[0];','UnsupportedOperands'),
 'null_dec':('$a=[null];return $a[0]--;','UnsupportedOperands'),
 'text_dec':('$o=new stdClass();$o->v="abc";return --$o->v;','UnsupportedOperands'),
 'compound_value':('$a=[[]];return ++$a[0];','UnsupportedValue'),
 'cumulative':('$s="'+'a'*32768+'";$a=[$s];for($i=0;$i<2048;$i++){$a[0]=$s;$b=$a[0]++;}','ResourceLimit'),
 'cumulative_frames':('function f($s){$a=[$s];return $a[0]++;}$s="'+'a'*32768+'";for($i=0;$i<2048;$i++){$b=f($s);}','ResourceLimit'),
}
rows=[]
for name,(src,v,stdout) in cases.items():
    path=work/(name+'.php');path.write_text(src);expected=rec(v)
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr[:500],stdout,expected[:500]))
    if oracle:print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        (out/'compound-update-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('COMPOUND_UPDATE',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('COMPOUND_UPDATE_REJECTION',name,'PASS (both modes)',flush=True)
print('COMPOUND_UPDATE_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('COMPOUND_UPDATE_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_COMPOUND_UPDATE: PASS')
