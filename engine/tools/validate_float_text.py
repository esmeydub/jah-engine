#!/usr/bin/env python3
"""Typed oracle for default precision float rendering."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'float-text';work.mkdir()
def typed(v):
    if isinstance(v,bool): return f'boolean:{int(v)}\n'.encode()
    if isinstance(v,int): return f'integer:{v}\n'.encode()
    if isinstance(v,float): return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes): return f'string:{len(v)}:{v.hex()}\n'.encode()
    raise ValueError(v)
cases={}
def add(name,body,v,stdout=b''):cases[name]=('<?php '+body,v,stdout)

import math, random
# Independent decimal oracle, Python's correctly rounded general formatting,
# with PHP's exponent notation; each result is also checked against PHP.
def render(x):
    if math.isnan(x): return b'NAN'
    if math.isinf(x): return b'-INF' if x<0 else b'INF'
    s=format(x,'.14g')
    if 'e' in s:
        m,e=s.split('e');s=m+('.0' if '.' not in m else '')+'E'+('+' if int(e)>=0 else '-')+str(abs(int(e)))
    return s.encode()
rng=random.Random(46001)
values=[0.,-0.,1.,-1.,1.5,-2.75,1e-4,1e-5,1e13,1e14,1e20,9.99999999999995e13,9.99999999999995e-5,1.234567890123456,123456789012345.,1.23456789012345,1.23456789012355,2.2250738585072014e-308,5e-324,1.7976931348623157e308]
while len(values)<300:
    x=struct.unpack('>d',rng.getrandbits(64).to_bytes(8,'big'))[0]
    if math.isfinite(x):values.append(x)
for i,x in enumerate(values):
    # Decode exact decimal via the previously validated explicit conversion.
    expr='(float)"'+repr(x)+'"'; expected=render(x)
    add(f'cast_{i}',f'$a={expr};return (string)$a;',expected)
    add(f'concat_{i}',f'$a={expr};return "x" . $a . true;',b'x'+expected+b'1')
    add(f'echo_{i}',f'$a={expr};echo $a;return 1;',1,expected)
for name,expr,expected in [('nan','(-1)**0.5',b'NAN'),('inf','1e300*1e300',b'INF'),('negative_inf','-1e300*1e300',b'-INF'),('negative_zero','-0.0',b'-0'),('numeric','1.234567890123456',b'1.2345678901235')]:
    add(name+'_cast',f'$a={expr};return (string)$a;',expected)
    add(name+'_echo_numeric',f'$a={expr};echo $a;return 1;',1,expected)
    add(name+'_concat',f'$a={expr};return $a . null;',expected)
for name,src,v,stdout in [
 ('binary',r'$a=1.5;return "\x00" . $a . "\xff";',b'\x001.5\xff',b''),
 ('property_alias','$o=new stdClass();$o->x=1.5;$r=&$o->x;$o->x.=2.25;return $r;',b'1.52.25',b''),
 ('array_cow','$a=[1.5];$b=$a;$b[0].=2.25;return $a[0]===1.5 && $b[0]==="1.52.25";',True,b''),
 ('call','function f($a){echo $a;return (string)$a;}return f(1.5);',b'1.5',b'1.5'),
 ('lazy','return false && (string)(1/0);',False,b''),
 ('left_concat','return 1.5 . 2.25;',b'1.52.25',b'')]:add(name,src,v,stdout)
negative={
 'array_cast':('return (string)[];','UnsupportedOperands'),
 'object_cast':('$o=new stdClass();return (string)$o;','UnsupportedOperands'),
 'array_echo':('echo [];','UnsupportedOperands'),
 'object_echo':('$o=new stdClass();echo $o;','UnsupportedOperands'),
 'concat_limit':('$s="x";for($i=0;$i<20;$i++){$s.=$s;}return $s . 1.5;','LimitExceeded'),
 'echo_limit':('$s="x";for($i=0;$i<20;$i++){$s.=$s;}echo $s,1.5;','LimitExceeded'),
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
            (out/'float-text-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('FLOAT_TEXT',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'float-text-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        expected_output = b'x' * 1_048_576 if name == 'echo_limit' else b''
        if b.returncode != 1 or b.stdout != expected_output or expected.encode() not in b.stderr:
            raise RuntimeError((name, mode, b.returncode, len(b.stdout), b.stdout[:80], b.stderr[:200], expected))
        if name == 'echo_limit' and b.stderr != b'execution error: Data(LimitExceeded)\n':
            raise RuntimeError((name, mode, b.stderr[:200]))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('FLOAT_TEXT_REJECTION',name,'PASS (both modes)',flush=True)
print('FLOAT_TEXT_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('FLOAT_TEXT_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_FLOAT_TEXT: PASS')
