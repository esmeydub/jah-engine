#!/usr/bin/env python3
"""Float/string comparison at default precision, with independent oracle."""
import json, math, random, re, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'float-string-comparison';work.mkdir()
def typed(v):return ('boolean:'+str(int(v)) if isinstance(v,bool) else 'integer:'+str(v)).encode()+b'\n'
def render(x):
    if math.isnan(x):return b'NAN'
    if math.isinf(x):return b'-INF' if x<0 else b'INF'
    s=format(x,'.14g')
    if 'e' in s:
        m,e=s.split('e');s=m+('.0' if '.' not in m else '')+'E'+('+' if int(e)>=0 else '-')+str(abs(int(e)))
    return s.encode()
def order(x,b):
    if math.isnan(x):return None
    if re.fullmatch(rb'[ \t\r\n\v\f]*[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?[ \t\r\n\v\f]*',b):
        y=float(b);return (x>y)-(x<y)
    a=render(x);return (a>b)-(a<b)
def literal(b):return '"'+''.join('\\x%02x'%c for c in b)+'"'
def float_expr(x):
    if math.isnan(x):return '(-1)**0.5'
    if math.isinf(x):return ('-' if x<0 else '')+'(2**1024)'
    return '(float)"'+repr(x)+'"'
cases={}
def add(name,body,v,stdout=b''):cases[name]=('<?php '+body,v,stdout)
values=[0.,-0.,1.,-1.,1.5,1e-5,1e14,1.234567890123456,5e-324,1.7976931348623157e308,float('inf'),-float('inf'),float('nan')]
strings=[b'',b'0',b'1x',b'NAN',b'INF',b'-INF',b'\x00\xff',b'1e+',b'1e9999',b' 1.5 ',b'\xff']
pairs=[(x,b) for x in values for b in strings];pairs.extend((x,render(x)+b'x') for x in values)
rng=random.Random(47001)
for _ in range(40):
    x=struct.unpack('>d',rng.getrandbits(64).to_bytes(8,'big'))[0]
    if math.isfinite(x):pairs.append((x,render(x)+rng.choice([b'\x00',b'!',b'x',b'\xff'])))
ops=['==','!=','<>','<','<=','>','>=','<=>']
for i,(x,b) in enumerate(pairs):
    o=order(x,b);checks=[]
    for l,r,v in [('$a','$b',o),('$b','$a',None if o is None else -o)]:
        expected=[v==0,v!=0,v!=0,v is not None and v<0,v is not None and v<=0,v is not None and v>0,v is not None and v>=0,1 if v is None else v]
        for op,w in zip(ops,expected):checks.append(f'(({l} {op} {r}) === {str(w).lower()})')
    add(f'pair_{i}',f'$a={float_expr(x)};$b={literal(b)};return '+' && '.join(checks)+';',True)
for name,src,v,stdout in [
 ('array','return [1.5]<["1.5x"];',True,b''),
 ('array_inf','return [2**1024]==["INF"];',True,b''),
 ('array_nan','return [(-1)**0.5]<=>["NAN"];',1,b''),
 ('object','$a=new stdClass();$b=new stdClass();$a->x=2**1024;$b->x="INF";return $a==$b;',True,b''),
 ('object_alias','$a=new stdClass();$b=new stdClass();$a->x=1.5;$r=&$a->x;$b->x="1.5x";$old=$a<$b;$r=2.0;return $old && $a>$b;',True,b''),
 ('lazy','return true || ((1/0)<"x");',True,b''),
 ('call','function f($x){echo $x;return 1.5;}return f(1)<"1.5x";',True,b'1'),
 ('large_binary','return 1.5<"'+('x'*16000)+'";',True,b''),
 ('strict','return (2**1024)=="INF" && (2**1024)!=="INF";',True,b'')]:add(name,src,v,stdout)
negative={
 'arithmetic_prefix':('return "1x"+1.5;','UnsupportedOperands'),
 'object_numeric':('$a=new stdClass();return $a==1.5;','UnsupportedValue'),
 'undefined':('return $x<1.5;','UndefinedSlot'),
 'chain':('return 1.5<"x"<2.5;','compile error'),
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
            (out/'float-string-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('FLOAT_STRING_COMPARISON',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'float-string-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('FLOAT_STRING_COMPARISON_REJECTION',name,'PASS (both modes)',flush=True)
print('FLOAT_STRING_COMPARISON_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('FLOAT_STRING_COMPARISON_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_FLOAT_STRING_COMPARISON: PASS')
