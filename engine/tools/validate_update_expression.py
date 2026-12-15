#!/usr/bin/env python3
"""Typed prefix/postfix expression contracts; every positive case has an independent expectation."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'update-expression';work.mkdir()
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
values=[('zero','0',0),('one','1',1),('negative','-7',-7),('max','9223372036854775807',2**63-1),('min','(-9223372036854775807-1)',-2**63),('fraction','2.5',2.5),('negzero','-0.0',-0.0),('float_negative','-4.5',-4.5)]
for name,literal,old in [('str_zero','"000"',b'000'),('str_signed','"-12"',b'-12'),('str_float','"2.0"',b'2.0'),('str_exp','"1e2"',b'1e2'),('str_frac','".5"',b'.5'),('str_min','"-9223372036854775808"',b'-9223372036854775808'),('str_max','"9223372036854775807"',b'9223372036854775807'),('str_inf','"1e9999"',b'1e9999'),('str_underflow','"-1e-9999"',b'-1e-9999')]:values.append((name,literal,old))
for name,literal,old in values:
    for delta in (-1,1):
        v=(float(old) if any(c in old for c in b'.eE') else int(old)) if isinstance(old,bytes) else old
        new=v+delta
        if isinstance(new,int) and not -2**63<=new<2**63:new=float(new)
        op='++' if delta==1 else '--'
        for pre in (False,True):
            expr=op+'$a' if pre else '$a'+op
            result=new if pre else old
            for general in (False,True):
                start='$unused=[];' if general else ''
                # scalar return to exercise numeric route when eligible
                add(f'{name}_{delta}_{pre}_{general}_result',start+f'$a={literal};return {expr};',result)
            add(f'{name}_{delta}_{pre}_both',f'$a={literal};$b={expr};return [$b,$a];',[result,new])
for name,old,new in [('z',b'z',b'aa'),('ZZ',b'ZZ',b'AAA'),('Z9',b'Z9',b'AA0'),('9Z',b'9Z',b'10A'),('abc',b'abc',b'abd'),('a9z',b'a9z',b'b0a'),('prefix',b'2x',b'2y')]:
    for pre in (False,True):
        expr='++$a' if pre else '$a++'
        add(f'carry_{name}_{pre}',f'$a="{old.decode()}";$b={expr};return [$b,$a];',[new if pre else old,new])
add('null_post','$a=null;$b=$a++;return [$b,$a];',[None,1])
add('null_pre','$a=null;$b=++$a;return [$b,$a];',[1,1])
add('null_numeric_route','$a=null;return $a++;',None)
add('alias_post','$a="z";$r=&$a;$b=$r++;return [$b,$r,$a];',[b'z',b'aa',b'aa'])
add('alias_pre','$a=1;$r=&$a;$b=++$r;return [$b,$a];',[2,2])
add('property_alias','$o=new stdClass();$o->v="Z9";$r=&$o->v;$b=$r++;return [$b,$o->v];',[b'Z9',b'AA0'])
add('copy','$a="Z9";$b=$a;$c=$a++;return [$a,$b,$c];',[b'AA0',b'Z9',b'Z9'])
add('self_assignment','$a="02";$a=$a++;return $a;',b'02')
add('self_assignment_alias','$a=3;$r=&$a;$a=$r++;return [$r,$a];',[3,3])
add('call_ref','function f(&$a){return $a++;}$a="z";$b=f($a);return [$a,$b];',[b'aa',b'z'])
add('call_value','function f($a){return ++$a;}$a=2;$b=f($a++);return [$a,$b];',[3,3])
add('call_args','function f($x,$y){return [$x,$y];}$a=1;return f($a++,++$a);',[1,3])
add('named_args','function f($x,$y){return [$x,$y];}$a=1;return f(y:$a++,x:++$a);',[3,1])
add('array_list','$a=1;return [$a++,++$a,$a--,--$a,$a];',[1,3,3,1,1])
add('array_index','$a=[10,20,30];$i=0;$v=$a[$i++];return [$i,$v];',[1,10])
add('array_set','$a=[];$i=0;$a[$i++]=7;return [$i,$a];',[1,[7]])
add('property_set','$o=new stdClass();$a=1;$o->v=$a++;return [$a,$o->v];',[2,1])
add('echo','$a=2;echo $a++,++$a;return $a;',4,b'24')
add('post_pow','$a=2;return $a++**2;',4)
add('pre_pow','$a=2;return ++$a**2;',9)
add('negative_post','$a=2;return -$a++;',-2)
add('negative_pre','$a=2;return -++$a;',-3)
add('two_prefix','$a=1;return ++$a + ++$a;',5)
add('two_postfix','$a=1;return $a++ + $a++;',3)
add('mixed_prefix_postfix','$a=1;return ++$a + $a++;',4)
add('alias_sequence','$a=1;$r=&$a;return $r++ + ++$a;',4)
add('lazy_and','$a=1;$b=false && $a++;return [$a,$b];',[1,False])
add('lazy_or','$a=1;$b=true || ++$a;return [$a,$b];',[1,True])
add('lazy_ternary','$a=1;$b=true?$a++:++$a;return [$a,$b];',[2,1])
add('coalesce_nonnull','$a=1;$b=$a++ ?? 3;return [$a,$b];',[2,1])
add('coalesce_null','$a=null;$b=$a++ ?? 3;return [$a,$b];',[1,3])
add('empty','$a=0;$b=empty($a++);return [$a,$b];',[1,True])
add('short_ternary','$a=0;$b=$a++ ?: 3;return [$a,$b];',[1,3])
add('match','$a=1;$b=match($a++){1=>++$a,default=>0};return [$a,$b];',[3,3])
add('while','$i=0;$s=0;while($i++<3){$s+=$i;}return [$i,$s];',[4,6])
add('for_condition','$i=0;$s=0;for(;$i++<3;){$s+=$i;}return [$i,$s];',[4,6])
add('do_condition','$i=0;$s=0;do{$s+=$i;}while(++$i<3);return [$i,$s];',[3,3])
add('loop_prefix','$i=0;$s=0;while(++$i<=3){$s+=$i;}return [$i,$s];',[4,6])
add('large_cow','$a="'+'z'*4096+'";$b=$a++;return [$b,$a];',[b'z'*4096,b'a'*4097])
negative={
 'literal':('return 1++;','compile error'),
 'prefix_literal':('return ++1;','compile error'),
 'chain':('$a=1;return ++$a++;','compile error'),
 'chain_post':('$a=1;return $a++++;','compile error'),
 'array_pre':('$a=[1];return ++$a[];','compile error'),
 'array_post':('$a=[1];return $a[]++;','compile error'),
 'property_pre':('$o=new stdClass();$o->v=1;return ++$o->v->x;','compile error'),
 'property_post':('$o=new stdClass();$o->v=1;return $o->v->x++;','compile error'),
 'ref_arg':('function f(&$a){}$a=1;f($a++);','compile error'),
 'isset':('$a=1;return isset($a++);','compile error'),
 'undefined':('return $a++;','UndefinedSlot'),
 'bool':('$a=true;return ++$a;','UnsupportedOperands'),
 'null_dec':('$a=null;return $a--;','UnsupportedOperands'),
 'empty':('$a="";return $a++;','UnsupportedOperands'),
 'text_dec':('$a="abc";return --$a;','UnsupportedOperands'),
 'array':('$a=[];return $a++;','UnsupportedValue'),
 'object':('$a=new stdClass();return ++$a;','UnsupportedValue'),
 'cumulative':('$s="'+'a'*32768+'";for($i=0;$i<2048;$i++){$a=$s;$b=$a++;}','ResourceLimit'),
 'cumulative_frames':('function f($a){return $a++;}$s="'+'a'*32768+'";for($i=0;$i<2048;$i++){$b=f($s);}','ResourceLimit'),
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
        (out/'update-expression-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('UPDATE_EXPRESSION',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('UPDATE_EXPRESSION_REJECTION',name,'PASS (both modes)',flush=True)
print('UPDATE_EXPRESSION_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('UPDATE_EXPRESSION_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_UPDATE_EXPRESSION: PASS')
