#!/usr/bin/env python3
"""Typed oracle for explicit conversions and scalar concatenation."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'scalar-cast';work.mkdir()
def typed(v):
    if isinstance(v,bool): return f'boolean:{int(v)}\n'.encode()
    if isinstance(v,int): return f'integer:{v}\n'.encode()
    if isinstance(v,float): return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes): return f'string:{len(v)}:{v.hex()}\n'.encode()
    raise ValueError(v)
cases={}
def add(name,body,v,stdout=b''):cases[name]=('<?php '+body,v,stdout)
values=[('null','null',0,0.,False,b''),('false','false',0,0.,False,b''),('true','true',1,1.,True,b'1'),('zero','0',0,0.,False,b'0'),('int','42',42,42.,True,b'42'),('negative','-42',-42,-42.,True,b'-42'),('min','(-9223372036854775807-1)',-2**63,float(-2**63),True,b'-9223372036854775808'),('max','9223372036854775807',2**63-1,float(2**63-1),True,b'9223372036854775807'),('numstr','"002"',2,2.,True,b'002'),('negstr','"-004"',-4,-4.,True,b'-004'),('decimal','"-2.75"',-2,-2.75,True,b'-2.75'),('float','-2.75',-2,-2.75,True,None),('negzero','-0.0',0,-0.,False,None),('negzero_str','"-00"',0,-0.,True,b'-00'),('exp','"1e3"',1000,1000.,True,b'1e3'),('ws',r'" \t+12\n"',12,12.,True,b' \t+12\n'),('empty_array','[]',0,0.,False,None),('array','[0]',1,1.,True,None),('high_str','"9223372036854775808"',2**63-1,float(2**63),True,b'9223372036854775808'),('low_str','"-1e20"',-2**63,-1e20,True,b'-1e20'),('inf_str','"1e9999"',0,float('inf'),True,b'1e9999'),('underflow','"-1e-9999"',0,-0.,True,b'-1e-9999')]
for name,expr,i,f,b,t in values:
    for op,v in [('int',i),('integer',i),('float',f),('double',f),('bool',b),('boolean',b),('string',t),('binary',t)]:
        if v is not None:add(name+'_'+op,'$a='+expr+';return ('+op+')$a;',v)
text_values=[(name,expr,t) for name,expr,_,_,_,t in values if t is not None]+[('empty','""',b''),('binary',r'"\x00\xff"',b'\0\xff'),('word','"hello"',b'hello')]
for n1,e1,v1 in text_values:
    for n2,e2,v2 in text_values:
        add('concat_'+n1+'_'+n2,'$a='+e1+';$b='+e2+';return $a . $b;',v1+v2)
for name,body,v in [
 ('truth_empty','return (bool)"";',False),('truth_binary',r'return (bool)"\x00";',True),('truth_string_zero','return (bool)"0";',False),('truth_object','return (bool)new stdClass();',True),('truth_nan','return (bool)((-1)**0.5);',True),('native_nan_int','return (int)((-1)**0.5);',0),('native_inf_int','return (int)(1e300*1e300);',0),('precedence_power','return (int)2.9**2;',8),('precedence_add','return (int)2.9+1.5;',3.5),('uppercase','return ( InTeGeR ) "23";',23),('tabs','return (\tbool\t)"00";',True),('chained','return (string)(int)"-4.75";',b'-4'),('array_read','$a=["-2.9"];return (int)$a[0];',-2),('property','$o=new stdClass();$o->a=7;return (string)$o->a;',b'7'),('alias','$a=12;$r=&$a;$r.="x";return $a;',b'12x'),('array_cow','$a=[12];$b=$a;$b[0].="x";return $a[0]===12 && $b[0]==="12x";',True),('property_concat','$a=new stdClass();$a->x=true;$a->x.=42;return $a->x;',b'142'),('call','function f($x){return (string)$x;}return f(-19);',b'-19'),('lazy','return false && (string)1.5;',False),('cast_copy','$a="9";$b=(string)$a;$b.="x";return $a;',b'9'),('concat_empty_copy','$a="9";$b=$a . null;$b.="x";return $a;',b'9'),('once','$i=0;$a=(string)++$i;return $a . $i;',b'11')]:add(name,body,v)
# R1: retain original cases and expand the failing compiler path.
for name,body,value in [('r1_nested_cow', "$a=[[12]];$b=$a;$b[0][0].='x';return $a[0][0]===12 && $b[0][0]==='12x';", True), ('r1_property_path', "$a=[[12]];$o=new stdClass();$o->x=$a;$o->x[0][0].=true;return $a[0][0]===12 && $o->x[0][0]==='121';", True), ('r1_property_alias', "$o=new stdClass();$o->x=true;$r=&$o->x;$o->x.=42;return $r==='142' && $o->x==='142';", True), ('r1_key_once', "$a=['a','b'];$i=0;$a[$i++].='!';return $i===1 && $a[0]==='a!' && $a[1]==='b';", True), ('r1_rhs_array', "function f(&$a,&$i){$a=['X','Y'];$i=1;return '!';}$a=['a','b'];$i=0;$a[$i].=f($a,$i);return $a[0]==='X' && $a[1]==='Y!';", True), ('r1_rhs_object', "function f(&$o){$o=new stdClass();$o->x='Y';return '!';}$o=new stdClass();$o->x='X';$p=$o;$o->x.=f($o);return $o->x==='Y!' && $p->x==='X';", True), ('r1_rhs_nested', "function f(&$a,&$i,&$j){$a=[['X','Y'],['Z','W']];$i=1;$j=1;return '!';}$a=[['a','b'],['c','d']];$i=0;$j=0;$a[$i][$j].=f($a,$i,$j);return $a[1][1];", b'W!'), ('r1_rhs_property_array', "function f(&$o,&$i){$o=new stdClass();$o->x=['Y','Z'];$i=1;return '!';}$o=new stdClass();$o->x=['A','B'];$p=$o;$i=0;$o->x[$i].=f($o,$i);return $o->x[1]==='Z!' && $p->x[1]==='B';", True), ('r1_alias_root', "$a=[12];$r=&$a;$b=$a;$r[0].='x';return $a[0]==='12x' && $b[0]===12;", True), ('r1_self_concat', "$a=['ab'];$a[0].=$a[0];return $a[0];", b'abab'), ('r1_property_array_alias', "$o=new stdClass();$o->x=[12];$r=&$o->x;$b=$r;$o->x[0].='x';return $r[0]==='12x' && $b[0]===12;", True), ('r1_null', '$a=[null];$a[0].=false;return $a[0];', b''), ('r1_binary', '$a=["\\x00"]; $a[0].="\\xff";return $a[0];', b'\x00\xff'), ('r1_lazy', "$a=['a'];if(false){$a[0].=1/0;}return $a[0];", b'a')]:add(name,body,value)
add('partial_numeric','return (int)"12x";',12)
add('nonnumeric','return (float)"word";',0.0)
add('native_outside','return (int)9223372036854775808.0;',-2**63)
add('float_text','return (string)1.5;',b'1.5')
add('float_concat','return "x" . 1.5;',b'x1.5')
negative={
 'r1_missing_array':('$a=[];$a[0].="x";','MissingArrayKey'),
 'r1_missing_property':('$o=new stdClass();$o->x.="x";','MissingProperty'),
 'r1_append':('$a=[];$a[].="x";','compile error'),
 'r1_property_append':('$o=new stdClass();$o->x=[];$o->x[].="x";','compile error'),
 'r1_path_limit':('$a=["x"];for($i=0;$i<20;$i++){$a[0].=$a[0];}$a[0].="x";','LimitExceeded'),
 'array_text':('return (string)[];','UnsupportedOperands'),
 'object_text':('$a=new stdClass();return (string)$a;','UnsupportedOperands'),
 'object_int':('$a=new stdClass();return (int)$a;','UnsupportedOperands'),
 'limit':('$s="x";for($i=0;$i<20;$i++){$s.=$s;}return $s . "x";','LimitExceeded'),
 'budget':('$s="x";for($i=0;$i<20;$i++){$s.=$s;}for($i=0;$i<64;$i++){$r=$s . null;}return 1;','ResourceLimit'),
 'shared_budget':('function f($x){return (string)$x;}$s="1";for($i=0;$i<20;$i++){$s.=$s;}for($i=0;$i<40;$i++){$r=f($s);$v=$s . null;}return 1;','ResourceLimit'),
}
rows=[]
for name,(src,v,stdout) in cases.items():
    path=work/(name+'.php');path.write_text(src);expected=typed(v)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr,stdout,expected))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:
            (out/'scalar-cast-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('SCALAR_CAST',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'scalar-cast-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('SCALAR_CAST_REJECTION',name,'PASS (both modes)',flush=True)
print('SCALAR_CAST_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('SCALAR_CAST_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_SCALAR_CAST: PASS')
