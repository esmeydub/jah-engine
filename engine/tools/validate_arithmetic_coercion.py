#!/usr/bin/env python3
"""Typed and byte-exact differential contracts for restricted arithmetic coercions."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'arithmetic-coercion';work.mkdir()
def rec(v):
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,float):return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    raise TypeError(v)
# Exact small operands; independent expectations computed from the numeric values,
# not from PHP output or the candidate. Always use variables to avoid folding.
values=[('true','true',1),('false','false',0),('null','null',0),
 ('integer_string','"2"',2),('space_string','" +03 "',3),
 ('negative_string','"-2"',-2),('fraction_string','".5"',0.5),
 ('exponent_string','"2e0"',2.0),('integer','3',3),('float','1.5',1.5)]
cases={}
for an,a,x in values:
    for bn,b,y in values:
        for name,op,v in [('add','+',x+y),('sub','-',x-y),('mul','*',x*y)]:
            cases[f'{an}_{name}_{bn}']=(f'<?php $a={a};$b={b};return $a{op}$b;',v,b'')
        if y != 0:
            v=x//y if isinstance(x,int) and isinstance(y,int) and x%y==0 else x/y
            cases[f'{an}_div_{bn}']=(f'<?php $a={a};$b={b};return $a/$b;',v,b'')
        if isinstance(y,int) and 0<=y<=3:
            cases[f'{an}_pow_{bn}']=(f'<?php $a={a};$b={b};return $a**$b;',x**y,b'')
    for name,op,v in [('plus','+',+x),('minus','-',-x)]:
        cases[f'{name}_{an}']=(f'<?php $a={a};return {op}$a;',v,b'')
# Explicit boundary, type, signed zero and effect contracts.
extra={
 'min_int':('return +"-9223372036854775808";',-(2**63),b''),
 'min_trailing':('return +"-9223372036854775808 ";',-float(2**63),b''),
 'negate_min':('return -"-9223372036854775808";',float(2**63),b''),
 'max_int':('return +"9223372036854775807";',2**63-1,b''),
 'overflow_int':('return +"9223372036854775808";',float(2**63),b''),
 'overflow_sum':('return "9223372036854775807"+true;',float(2**63),b''),
 'overflow_sub':('return "-9223372036854775808"-1;',-float(2**63),b''),
 'overflow_mul':('return "4294967296"*"4294967296";',float(2**64),b''),
 'overflow_div':('return "-9223372036854775808"/"-1";',float(2**63),b''),
 'overflow_pow':('return "2"**"63";',float(2**63),b''),
 'negative_pow':('return "-2"**"-3";',-0.125,b''),
 'float_pow':('return "4.0"**".5";',2.0,b''),
 'negative_zero_plus':('$a="-0.0";return +$a;',-0.0,b''),
 'positive_zero_minus':('$a="0.0";return -$a;',-0.0,b''),
 'negative_zero_minus':('$a="-0.0";return -$a;',0.0,b''),
 'negative_zero_mul':('return "-0.0"*true;',-0.0,b''),
 'integer_zero':('return +"-000";',0,b''),
 'trailing_dot':('return +"5.";',5.0,b''),
 'leading_zero_decimal':('return +"010";',10,b''),
 'full_whitespace':(r'return +"\t\n\r\v\f +2 ";',2,b''),
 'infinity':('return +"1e9999";',float('inf'),b''),
 'underflow':('return +"-1e-9999";',-0.0,b''),
 'zero_exp':('return +"0e9999";',0.0,b''),
 'long_zero_prefix':('return +"'+('0'*16000)+'2";',2,b''),
 'precision':('return +"9007199254740993";',9007199254740993,b''),
 'nan_result':('return ("-1.0"**".5") === ("-1.0"**".5");',False,b''),
 'alias_update':('$a="02";$r=&$a;$r+=true;return $a;',3,b''),
 'no_mutation':('$a="02";$b=$a+true;echo $a;return $b;',3,b'02'),
 'array_read':('$a=["2",true];return $a[0]+$a[1];',3,b''),
 'property_read':('$o=new stdClass();$o->x="4";return $o->x/true;',4,b''),
 'argument':('function f($x,$y){return $x*$y;}return f("6",true);',6,b''),
 'call_once':('function f(&$n){$n++;echo $n;return "2";}$n=0;return f($n)+true;',3,b'1'),
 'lazy':('return false && ("word"+1);',False,b''),
 'ternary':('return true ? "4"+1 : "word"+1;',5,b''),
 'all_updates':('$a="8";$a+=true;$a-=null;$a*="2";$a/="3";$a**="2";return $a;',36,b''),
 'strict_unchanged':('$a="2";$b=$a+0;return $a!==$b;',True,b''),
 'inc_int':('$a=2;$a++;return $a;',3,b''),
 'dec_float':('$a=2.0;--$a;return $a;',1.0,b''),
 'inc_overflow':('$a=9223372036854775807;$a++;return $a;',float(2**63),b''),
 'general_route':('$a=true;$b=null;$unused=[];return $a+$b;',1,b''),
}
for name,(src,v,stdout) in extra.items():cases[name]=('<?php '+src,v,stdout)
cases.update({
 'mod_pending_supported':('<?php '+'return "4"%3;',1,b''),
 'mod_bool_pending_supported':('<?php '+'return true%2;',1,b''),
 'bit_pending_supported':('<?php '+'return "4"|1;',5,b''),
 'shift_pending_supported':('<?php '+'return 1<<"2";',4,b''),
})
cases['inc_string_pending_supported']=('<?php '+'$a="2";$a++;return $a;',3,b'')
cases['dec_string_pending_supported']=('<?php '+'$a="2";--$a;return $a;',1,b'')
cases['inc_null_pending_supported']=('<?php '+'$a=null;$a++;return $a;',1,b'')
negative={
 'prefix':('return "2x"+1;','UnsupportedOperands'),
 'nonnumeric':('return "word"-1;','UnsupportedOperands'),
 'empty':('return ""*1;','UnsupportedOperands'),
 'white':('return "  "+1;','UnsupportedOperands'),
 'hex':('return +"0x10";','UnsupportedOperands'),
 'separator':('return +"1_0";','UnsupportedOperands'),
 'bad_exp':('return +"1e+";','UnsupportedOperands'),
 'nul':(r'return +"1\0";','UnsupportedOperands'),
 'non_ascii':(r'return +"\xff";','UnsupportedOperands'),
 'division_zero_string':('return 1/"-0.0";','DivisionByZero'),
 'division_zero_bool':('return 1/false;','DivisionByZero'),
 'zero_negative':('return "0"**"-1";','DeprecatedZeroPower'),
 'inc_bool_pending':('$a=true;$a++;return $a;','UnsupportedOperands'),
 'general_inc_pending':('$a=true;$unused=[];$a++;return $a;','UnsupportedOperands'),
 'array':('return [1]*"2";','UnsupportedValue'),
 'object':('$o=new stdClass();return $o+1;','UnsupportedValue'),
 'undefined':('return $missing+"2";','UndefinedSlot'),
}
rows=[]
for name,(src,v,stdout) in cases.items():
    path=work/(name+'.php');path.write_text(src);expected=rec(v)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr,stdout,expected))
    if oracle:print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        (out/'arithmetic-coercion-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('ARITHMETIC_COERCION',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('ARITHMETIC_COERCION_REJECTION',name,'PASS (both modes)',flush=True)
print('ARITHMETIC_COERCION_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('ARITHMETIC_COERCION_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_ARITHMETIC_COERCION: PASS')
