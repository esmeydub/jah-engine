#!/usr/bin/env python3
"""Typed and byte-exact differential contracts for integer-context coercions."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'integer-coercion';work.mkdir()
def rec(v):
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,float):return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    raise TypeError(v)
# Independent expectations: signed 64-bit wrap and truncation-toward-zero remainder.
values=[('true','true',1,None),('false','false',0,None),('null','null',0,None),
 ('int','7',7,None),('negative','-9',-9,None),('float','3.0',3,None),
 ('float_negative','-4.0',-4,None),('float_zero','-0.0',0,None),
 ('string','"02"',2,b'02'),('decimal_string','"3.0"',3,b'3.0'),
 ('exponent_string','"2e1"',20,b'2e1'),('negative_string','"-2"',-2,b'-2'),
 ('zero_string','"-0.0"',0,b'-0.0'),('whitespace_string',r'" \t+03 \n"',3,b' \t+03 \n')]
def wrap(x):return ((x+2**63)%2**64)-2**63
def rem(x,y):return (abs(x)%abs(y))*(-1 if x<0 else 1)
def byte_op(op,a,b):
    if op=='|':return bytes(x|y for x,y in zip(a.ljust(max(len(a),len(b)),b'\0'),b.ljust(max(len(a),len(b)),b'\0')))
    return bytes((x&y if op=='&' else x^y) for x,y in zip(a,b))
cases={}
for an,a,x,ax in values:
    for bn,b,y,bx in values:
        for name,op,v in [('and','&',x&y),('or','|',x|y),('xor','^',x^y)]:
            if ax is not None and bx is not None:v=byte_op(op,ax,bx)
            cases[f'{an}_{name}_{bn}']=(f'<?php $a={a};$b={b};return $a{op}$b;',v,b'')
        if y:cases[f'{an}_mod_{bn}']=(f'<?php $a={a};$b={b};return $a%$b;',rem(x,y),b'')
        if y>=0:
            cases[f'{an}_shl_{bn}']=(f'<?php $a={a};$b={b};return $a<<$b;',wrap(x<<y),b'')
            cases[f'{an}_shr_{bn}']=(f'<?php $a={a};$b={b};return $a>>$b;',x>>y,b'')
    if an not in ('true','false','null'):
        cases[f'not_{an}']=(f'<?php $a={a};return ~$a;',~x if ax is None else bytes(255-v for v in ax),b'')
extra={
 'minimum':('return "-9223372036854775808" % -1;',0,b''),
 'minimum_float':('return (0-9223372036854775808.0) % 3;',-2,b''),
 'minimum_trailing':('return "-9223372036854775808 " % 3;',-2,b''),
 'maximum':('return "9223372036854775807" & 7;',7,b''),
 'largest_inrange_float':('return 9223372036854774784.0 | 1;',9223372036854774785,b''),
 'large_shift':('return "1" << "64";',0,b''),
 'large_shift_right':('return "-1" >> "9223372036854775807";',-1,b''),
 'signed_shift':('return "1" << 63.0;',-2**63,b''),
 'underflow':('return "1e-9999" | 1;',1,b''),
 'long_zeros':('return "'+('0'*16000)+'7" % 3;',1,b''),
 'alias':('$a="6";$r=&$a;$r%=4.0;return $a;',2,b''),
 'updates':('$a="6";$a%=4.0;$a<<=true;$a|="1";$a^=2.0;$a&="7";$a>>=true;return $a;',3,b''),
 'property':('$o=new stdClass();$o->a="6";return $o->a%4.0;',2,b''),
 'array_read':('$a=["6",4.0];return $a[0]%$a[1];',2,b''),
 'general_route':('$unused=[];return 7.0&true;',1,b''),
 'call_once':('function f(&$n){$n++;echo $n;return "6";}$n=0;return f($n)%4.0;',2,b'1'),
 'no_mutation':('$a="02";$b=$a|1;echo $a;return $b;',3,b'02'),
 'lazy':('return true ? 7 : 1<<"-1";',7,b''),
 'strict_separate':('return "2"!==2;',True,b''),
 'bitwise_binary':(r'return "\x00\xff" | "\x80";',b'\x80\xff',b''),
}
for name,(src,v,stdout) in extra.items():cases[name]=('<?php '+src,v,stdout)
negative={
 'fraction_mod':('return 4.5%2;','UnsupportedOperands'),
 'fraction_bits':('return "2.5"|1;','UnsupportedOperands'),
 'fraction_shift':('return 1<<2.5;','UnsupportedOperands'),
 'fraction_not':('return ~1.5;','UnsupportedOperands'),
 'infinity':('return (2**1024)%3;','UnsupportedOperands'),
 'nan':('return ((-1.0)**.5)&1;','UnsupportedOperands'),
 'high_float':('return 9223372036854775808.0|1;','UnsupportedOperands'),
 'low_float':('return -9223372036854777856.0|1;','UnsupportedOperands'),
 'overflow_string':('return "9223372036854775808"%3;','UnsupportedOperands'),
 'infinite_string':('return "1e9999"%3;','UnsupportedOperands'),
 'prefix':('return "2x"%3;','UnsupportedOperands'),
 'text':('return "word"|1;','UnsupportedOperands'),
 'hex':('return "0x10"<<1;','UnsupportedOperands'),
 'empty':('return ""%2;','UnsupportedOperands'),
 'embedded_nul':(r'return "1\0"|1;','UnsupportedOperands'),
 'zero_string':('return 1%"-0.0";','ModuloByZero'),
 'zero_bool':('return 1%false;','ModuloByZero'),
 'zero_null':('return 1%null;','ModuloByZero'),
 'negative_shift':('return 1<<"-1";','NegativeShift'),
 'negative_shift_float':('return 1>>-1.0;','NegativeShift'),
 'not_bool':('return ~true;','UnsupportedOperands'),
 'not_null':('return ~null;','UnsupportedOperands'),
 'array':('return [1]%2;','UnsupportedValue'),
 'object':('$a=new stdClass();return $a|1;','UnsupportedValue'),
 'undefined':('return $a%2;','UndefinedSlot'),
}
rows=[]
for name,(src,v,stdout) in cases.items():
    path=work/(name+'.php');path.write_text(src);expected=rec(v)
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr,stdout,expected))
    if oracle:print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        (out/'integer-coercion-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('INTEGER_COERCION',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('INTEGER_COERCION_REJECTION',name,'PASS (both modes)',flush=True)
print('INTEGER_COERCION_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('INTEGER_COERCION_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_INTEGER_COERCION: PASS')
