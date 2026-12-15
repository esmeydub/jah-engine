#!/usr/bin/env python3
"""Typed and byte-exact differential contracts for numeric power."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'power';work.mkdir()
def rec(v):
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,float):return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    raise TypeError(v)
# Each expected result is independent of the oracle and of the candidate.
exprs={
 'basic':('2**10',1024),'right_assoc':('2**3**2',512),
 'parenthesis':('(2**3)**2',64),'negative_precedence':('-2**2',-4),
 'positive_precedence':('+2**3',8),'negative_base':('(-2)**3',-8),
 'bit_not':('~2**3',-9),'logical_not':('!0**2',True),
 'multiply':('2*3**2',18),'add':('1+2**3',9),'shift':('1<<2**3',256),
 'zero_exponent':('0**0',1),'zero_base':('0**9',0),
 'negative_exp':('2**-3',0.125),'negative_base_exp':('(-2)**-3',-0.125),
 'negative_nested':('2**-2**2',0.0625),'float_base':('2.0**3',8.0),
 'float_exp':('2**3.0',8.0),'fraction':('4.0**0.5',2.0),
 'zero_float':('0.0**0',1.0),'signed_zero':('(-0.0)**3',-0.0),
 'int_boundary':('2**62',2**62),'int_min':('(-2)**63',-(2**63)),
 'overflow':('2**63',float(2**63)),'overflow_odd':('(-2)**65',-float(2**65)),
 'overflow_square':('4294967296**2',float(2**64)),
 'huge_exp_one':('1**9223372036854775807',1),
 'huge_exp_negone':('(-1)**9223372036854775807',-1),
 'huge_exp_zero':('0**9223372036854775807',0),
 'infinity':('2**1024',float('inf')),'underflow':('2.0**-2000',0.0),
 'nan_predicate':('((-1.0)**0.5) === ((-1.0)**0.5)',False),
 'lazy':('false && (0**-1)',False),
}
cases={name:('<?php return '+expr+';',v,b'') for name,(expr,v) in exprs.items()}
cases.update({
 'variable':('<?php $x=3;$y=4;return $x**$y;',81,b''),
 'array':('<?php $a=[2,3];return $a[0]**$a[1];',8,b''),
 'property':('<?php $o=new stdClass();$o->a=3;return $o->a**2;',9,b''),
 'function':('<?php function f(&$x){$x++;echo $x;return 2;}$a=0;return f($a)**3;',8,b'1'),
 'alias_update':('<?php $a=2;$b=&$a;$b**=3;return $a;',8,b''),
 'for_update':('<?php $s=0;for($i=2;$i<100;$i**=2){$s+=$i;}return $s;',22,b''),
 'general_route':('<?php return 2**3**2;$unused=[];',512,b''),
 'ternary':('<?php return true?2**3:0**-1;',8,b''),
 'numeric_string':('<?php return "2"**3;',8,b''),
 'bool':('<?php return true**3;',1,b''),
 'null':('<?php return 2**null;',1,b''),
 'no_mutation':('<?php $x=2;$y=$x**3;echo $x;return $y;',8,b'2'),
})
cases['assignment_expression']=('<?php $a=2;return ($a**=3);',8,b'')
negative={
 'zero_negative':('return 0**-1;','execution error: DeprecatedZeroPower'),
 'zero_float_negative':('return (-0.0)**-1.0;','execution error: DeprecatedZeroPower'),
 'array':('return []**2;','execution error: UnsupportedValue'),
 'undefined':('return $missing**2;','execution error: UndefinedSlot'),
 'missing_operand':('return 2**;','compile error'),
 'default_expression':('function f($a=2**3){return $a;}return f();','compile error'),
 'depth':('return '+('2**'*100)+'1;','compile error'),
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
        (out/'power-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('POWER',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('POWER_REJECTION',name,'PASS (both modes)',flush=True)
print('POWER_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('POWER_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_POWERS: PASS')
