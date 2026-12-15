#!/usr/bin/env python3
"""Typed and byte-exact differential contracts for numeric unary and integer bit operators."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'integer-operators';work.mkdir()
def rec(v):
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,float):return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    raise TypeError(v)
# Each expected result is independent of the oracle and of the candidate.
exprs={
 'plus_literal':('+0x10',16),'plus_variable':('+$x',7),'minus_variable':('-$x',-7),
 'minus_parenthesis':('-(2+3)*4',-20),'chain':('- + -$x',7),'plus_float':('+$f',-0.0),
 'minus_zero':('-$f',0.0),'minus_positive_zero':('-(0.0)',-0.0),
 'min_negated':('-$min',float(2**63)), 'min_positive':('+$min',-(2**63)),
 'complement':('~0',-1),'complement_min':('~$min',2**63-1),'complement_twice':('~~$x',7),
 'and':('0xf0 & 0x3c',48),'or':('0xf0 | 0x3c',252),'xor':('0xf0 ^ 0x3c',204),
 'and_chain':('7 & 3 & 1',1),'or_chain':('1 | 2 | 4',7),'xor_chain':('7 ^ 3 ^ 1',5),
 'shift_left':('1 << 63',-(2**63)), 'shift_wrap':('3 << 63',-(2**63)),
 'shift_right':('-9 >> 2',-3),'shift_left_large':('7 << 64',0),
 'shift_right_large':('-7 >> 64',-1),'shift_right_positive_large':('7 >> 999',0),
 'shift_count_max':('1 << 9223372036854775807',0),'shift_zero':('-7 >> 0',-7),
 'shift_chain':('16 >> 2 << 1',8),'shift_add_precedence':('1 << 2+1',8),
 'bit_precedence':('1 | 2 ^ 3 & 6',1),'unary_precedence':('~1+4',2),
 'logical_precedence':('1 | 2 && 0',False),'strict_precedence':('(1 << 3) === 8',True),
 'short_circuit':('false && (1 << -1)',False),'ternary_lazy':('true ? -$x : (1 << -1)',-7),
 'coalesce_lazy':('$x ?? (1 << -1)',7),
}
# Avoid unrelated variables in numeric-only fixtures except where needed.
pre='$x=7;$f=-0.0;$min=-9223372036854775807-1;'
cases={name:('<?php '+pre+'return '+e+';',v,b'') for name,(e,v) in exprs.items()}
cases.update({
 'array_postfix':('<?php $a=[7];return -$a[0];',-7,b''),
 'property_postfix':('<?php $o=new stdClass();$o->v=7;return ~$o->v;',-8,b''),
 'alias':('<?php $a=7;$b=&$a;$b^=3;return -$a;',-4,b''),
 'call_once':('<?php function f(&$a){$a++;echo $a;return $a;}$x=0;return -f($x);',-1,b'1'),
 'signed_default':('<?php return f();function f($a=+0x10,$b=-0b11){return $a+$b;}',13,b''),
 'updates':('<?php $x=15;$x&=7;$x|=8;$x^=3;$x<<=1;$x>>=2;return $x;',6,b''),
 'for_update':('<?php $s=0;for($i=1;$i<16;$i<<=1){$s|=$i;}return $s;',15,b''),
 'general_bitwise':('<?php function f($v){return $v<<2;}$a=[3];return f($a[0]) | 1;',13,b''),
 'numeric_route':('<?php $a=7;return (-$a & 15) ^ 1;',8,b''),
 'general_route':('<?php $a=7;return (-$a & 15) ^ 1;$unused=[];',8,b''),
 'string_complement':('<?php return ~"x";',b'\x87',b''),
 'string_bitwise':('<?php return "x" | "y";',b'y',b''),
 'power_supported':('<?php return 2**3;',8,b''),
 'numeric_string':('<?php return +"7";',7,b''),
 'bool_sign':('<?php return -true;',-1,b''),
 'null_sign':('<?php return +null;',0,b''),
 'no_mutation':('<?php $x=7;$y=-$x;echo $x;return $y;',-7,b'7'),
})
# Deliberately unsupported domains remain explicit errors. These are not claims PHP rejects them.
cases.update({
 'float_bitwise_supported':('<?php '+'return 1.0 & 1;',1,b''),
 'float_shift_supported':('<?php '+'return 1 << 2.0;',4,b''),
 'float_complement_supported':('<?php '+'return ~1.0;',-2,b''),
})
cases['assignment_expression']=('<?php $a=1;return ($a<<=1);',2,b'')
negative={
 'negative_left':('return 1 << -1;','execution error: NegativeShift'),
 'negative_right':('return 1 >> -1;','execution error: NegativeShift'),
 'array_sign':('return -[1];','execution error: UnsupportedOperands'),
 'object_sign':('$x=new stdClass();return +$x;','execution error: UnsupportedOperands'),
 'undefined':('return -$missing;','execution error: UndefinedSlot'),
 'missing_shift_rhs':('return 1 << ;','compile error'),
 'missing_unary_rhs':('return ~;','compile error'),
 'depth':('return '+('~ '*100)+'1;','compile error'),
 'fuel':('while(true){}','execution error: StepLimit'),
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
        (out/'integer-operators-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('INTEGER_OPERATOR',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('INTEGER_OPERATOR_REJECTION',name,'PASS (both modes)',flush=True)
print('INTEGER_OPERATOR_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('INTEGER_OPERATOR_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_INTEGER_OPERATORS: PASS')
