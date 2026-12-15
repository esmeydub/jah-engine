#!/usr/bin/env python3
"""Typed oracle for explicit numeric prefix and native float conversions."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'numeric-cast';work.mkdir()
def typed(v):
    if isinstance(v,bool): return f'boolean:{int(v)}\n'.encode()
    if isinstance(v,int): return f'integer:{v}\n'.encode()
    if isinstance(v,float): return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes): return f'string:{len(v)}:{v.hex()}\n'.encode()
    raise ValueError(v)
cases={}
def add(name,body,v,stdout=b''):cases[name]=('<?php '+body,v,stdout)

import math,re,random
pattern=re.compile(rb'^[ \t\r\n\v\f]*([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)')
def text_literal(raw):return '"'+''.join('\\x%02x'%b for b in raw)+'"'
def expected(raw):
    m=pattern.match(raw)
    if not m:return 0,0.
    s=m[1]; f=float(s)
    if not math.isfinite(f):return 0,f
    i=int(s) if re.fullmatch(rb'[+-]?[0-9]+',s) else int(f)
    return max(-2**63,min(2**63-1,i)),f
prefixes=[b'',b' ',b'\t\r\n\v\f',b'\0',b'\xff']
cores=[b'12',b'-12',b'+12',b'002',b'-00',b'.5',b'-.5',b'1.',b'1e2',b'1e-2',b'1e+',b'1e-',b'.',b'+',b'-',b'1e9999',b'-1e9999',b'-1e-9999',b'9007199254740993',b'9223372036854775807',b'9223372036854775808',b'-9223372036854775808',b'-9223372036854775809',b'1e20',b'0xFF',b'0b10',b'INF',b'NAN',b'word',b'00000000000000000000000000000000001']
suffixes=[b'',b'abc',b'\0tail',b'\xff',b' ',b' e2',b'_123',b'.5',b'e+2']
raws=list(dict.fromkeys([a+b+c for a in prefixes[:3] for b in cores for c in suffixes[:4]]+[b+c for b in cores for c in suffixes[4:]]+[a+b for a in prefixes[3:] for b in cores]))
for j,raw in enumerate(raws):
    i,f=expected(raw);lit=text_literal(raw)
    add(f'prefix_{j}_int',f'$a={lit};return (int)$a;',i)
    add(f'prefix_{j}_float',f'$a={lit};return (float)$a;',f)
# Python's arbitrary precision integer is an independent modulo oracle.
def wrap(x):return (int(x)+2**63)%2**64-2**63 if math.isfinite(x) else 0
floats=['0.0','-0.0','0.5','-0.5','9223372036854774784.0','9223372036854775808.0','9223372036854777856.0','18446744073709549568.0','18446744073709551616.0','18446744073709555712.0','1e20','1e21','1e25','1e100','1e300','1.7976931348623157e308']
for j,s in enumerate(floats):
    for sign in (1,-1):
        x=sign*float(s);expr=s if sign==1 else '-('+s+')'
        add(f'native_{j}_{sign}',f'$a={expr};return (int)$a;',wrap(x))
for name,body,v in [
 ('native_inf','return (int)(1e300*1e300);',0),('native_nan','return (int)((-1)**0.5);',0),
 ('byref','function f(&$a){return (int)$a;}$s="12x";return f($s)===12 && $s==="12x";',True),
 ('array',' $a=["-2.5kg"];return (float)$a[0];',-2.5),
 ('property','$o=new stdClass();$o->x="17px";return (int)$o->x;',17),
 ('lazy','return false && (int)(1/0);',False),
 ('signed_zero','return (float)"-0e+bad";',-0.0)]:add(name,body,v)
add('float_text','return (string)1.5;',b'1.5')
negative={
 'arithmetic_prefix':('return "12x"+1;','UnsupportedOperands'),
 'integer_prefix':('return "12x"%3;','UnsupportedOperands'),
 'arithmetic_nonnumeric':('return "word"+1;','UnsupportedOperands'),
 'integer_loss':('return 1.5%2;','UnsupportedOperands'),
 'object_numeric':('$o=new stdClass();return (int)$o;','UnsupportedOperands'),
 'budget':('$s="1";for($i=0;$i<20;$i++){$s.=$s;}for($i=0;$i<64;$i++){$v=(int)$s;}return 1;','ResourceLimit'),
 'budget_frames':('function f($x){return (float)$x;}$s="1";for($i=0;$i<20;$i++){$s.=$s;}for($i=0;$i<40;$i++){$v=f($s);$w=$s . null;}return 1;','ResourceLimit'),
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
            (out/'numeric-cast-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('NUMERIC_CAST',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'numeric-cast-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('NUMERIC_CAST_REJECTION',name,'PASS (both modes)',flush=True)
print('NUMERIC_CAST_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('NUMERIC_CAST_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_NUMERIC_CAST: PASS')
