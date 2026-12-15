#!/usr/bin/env python3
"""Byte-exact differential contracts for PHP binary string bit operators."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'string-bits';work.mkdir()
def rec(v):
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    raise TypeError(v)

# All expected bytes independently specified; PHP is a second oracle.
exprs={
 'not':(r'~"\x00\xff\x55"',b'\xff\x00\xaa'),
 'not_empty':('~""',b''), 'and':(r'"\xf0\x55" & "\x0f\xaa"',b'\0\0'),
 'or':(r'"\xf0\x55" | "\x0f\xaa"',b'\xff\xff'),
 'xor':(r'"\xff\x55" ^ "\x0f\xaa"',b'\xf0\xff'),
 'and_short_left':(r'"\xf0" & "\xff\xaa"',b'\xf0'),
 'and_short_right':(r'"\xff\xaa" & "\xf0"',b'\xf0'),
 'or_short_left':(r'"\xf0" | "\x0f\xaa"',b'\xff\xaa'),
 'or_short_right':(r'"\x0f\xaa" | "\xf0"',b'\xff\xaa'),
 'xor_short_left':(r'"\xf0" ^ "\x0f\xaa"',b'\xff'),
 'xor_short_right':(r'"\x0f\xaa" ^ "\xf0"',b'\xff'),
 'and_empty':('"" & "abc"',b''),'or_empty':('"" | "abc"',b'abc'),
 'xor_empty':('"abc" ^ ""',b''),'or_both_empty':('"" | ""',b''),
 'numeric_strings':('"1" | "2"',b'3'),
 'embedded_null':(r'"\0A" | "\0\x02"',b'\0C'),
 'double_not':(r'~~"\x00\xff"',b'\x00\xff'),
 'unicode_bytes':(r'~"\u{e9}"',b'\x3c\x56'),
 'strict':(r'("\xff" ^ "\xff") === "\0"',True),
 'precedence':(r'"\x01" | "\x02" ^ "\x03" & "\x06"',b'\x01'),
 'lazy':('true ? ~"a" : (1 << -1)',b'\x9e'),
}
cases={k:('<?php return '+e+';',v,b'') for k,(e,v) in exprs.items()}
cases.update({
 'cow':(r'<?php $a="\xf0\x55";$b=$a;$b|="\x0f";return $a.$b;',b'\xf0\x55\xff\x55',b''),
 'alias':(r'<?php $a="\xf0\x55";$b=&$a;$b^="\x0f";return $a;',b'\xff',b''),
 'compound_and':(r'<?php $a="\xff\x55";$a&="\x0f";return $a;',b'\x0f',b''),
 'function':(r'<?php function f($v){return ~$v;}return f("\xff");',b'\0',b''),
 'property':(r'<?php $o=new stdClass();$o->x="\xff";return ~$o->x;',b'\0',b''),
 'array':(r'<?php $a=["\xff"];return ~$a[0];',b'\0',b''),
 'echo':(r'<?php echo ~"\xff";return "\xff" | "\0";',b'\xff',b'\0'),
 'call_once':(r'<?php function f(&$n){$n++;return "\x00";}$n=0;$x=~f($n);echo $n;return $x;',b'\xff',b'1'),
 'default':(r'<?php function f($x="\xff"){return ~$x;}return f();',b'\0',b''),
 'string_sign':('<?php return +"1";',1,b''),
 'all_bytes':('<?php return ~"'+''.join('\\x%02x'%i for i in range(256))+'";',bytes(255-i for i in range(256)),b''),
})
cases.update({
 'mixed_left_supported':('<?php '+'return "1" | 2;',3,b''),
 'mixed_right_supported':('<?php '+'return 1 & "2";',0,b''),
 'mixed_bool_supported':('<?php '+'return "1" ^ true;',0,b''),
 'string_shift_supported':('<?php '+'return "1" << 2;',4,b''),
 'float_not_supported':('<?php '+'return ~1.0;',-2,b''),
})
negative={
 'array_not':('return ~[1];','execution error: UnsupportedOperands'),
 'missing_operand':('return "a" | ;','compile error'),
 'undefined':('return ~$missing;','execution error: UndefinedSlot'),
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
        (out/'string-bits-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('STRING_BITS_OPERATOR',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('STRING_BITS_OPERATOR_REJECTION',name,'PASS (both modes)',flush=True)
print('STRING_BITS_OPERATOR_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('STRING_BITS_OPERATOR_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_STRING_BITS_OPERATORS: PASS')
