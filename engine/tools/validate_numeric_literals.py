#!/usr/bin/env python3
"""Compare typed returns and stdout against the official reference."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'numeric-literals';work.mkdir()
cases={'array_keys': (b'<?php $a=[0x10=>1,0b10=>2];return $a[16]+$a[2];', b'integer:3\n'),
 'binary': (b'<?php return 0b1010_0101;', b'integer:165\n'),
 'binary_upper': (b'<?php return 0B11;', b'integer:3\n'),
 'decimal_separator': (b'<?php return 1_000_000;', b'integer:1000000\n'),
 'defaults': (b'<?php function f($a=0x10,$b=0b11){return $a+$b;}return f();', b'integer:19\n'),
 'exponent': (b'<?php return 1e3;', b'double:408f400000000000\n'),
 'exponent_separator': (b'<?php return 1e0_2;', b'double:4059000000000000\n'),
 'exponent_signed': (b'<?php return 1.25E-2;', b'double:3f8999999999999a\n'),
 'float_separator': (b'<?php return 1_2.5_0;', b'double:4029000000000000\n'),
 'hex': (b'<?php return 0xDE_AD;', b'integer:57005\n'),
 'hex_upper': (b'<?php return 0Xff;', b'integer:255\n'),
 'leading_dot': (b'<?php return .5;', b'double:3fe0000000000000\n'),
 'leading_zero_float': (b'<?php return 08.5;', b'double:4021000000000000\n'),
 'legacy_octal': (b'<?php return 0755;', b'integer:493\n'),
 'legacy_separator': (b'<?php return 0_7;', b'integer:7\n'),
 'match': (b'<?php return match(0o10){8=>1,default=>0};', b'integer:1\n'),
 'max_decimal': (b'<?php return 9_223_372_036_854_775_807;', b'integer:9223372036854775807\n'),
 'max_hex': (b'<?php return 0x7fff_ffff_ffff_ffff;', b'integer:9223372036854775807\n'),
 'negative_radix': (b'<?php return -0x80;', b'integer:-128\n'),
 'octal': (b'<?php return 0o7_1;', b'integer:57\n'),
 'octal_upper': (b'<?php return 0O12;', b'integer:10\n'),
 'signed_zero': (b'<?php return -0e0;', b'double:8000000000000000\n'),
 'trailing_dot': (b'<?php return 2.;', b'double:4000000000000000\n'),
 'trailing_dot_exp': (b'<?php return 1.e2;', b'double:4059000000000000\n')}
negative={'bad_binary': b'<?php return 0b102;',
 'bad_hex': b'<?php return 0x;',
 'bad_legacy': b'<?php return 09;',
 'bad_octal': b'<?php return 0o8;',
 'float_overflow': b'<?php return 1e999;',
 'int_overflow': b'<?php return 0x8000000000000000;',
 'loop_radix': b'<?php while(true){break 0x1;}',
 'missing_exponent': b'<?php return 1e+;',
 'separator_double': b'<?php return 1__2;',
 'separator_end': b'<?php return 1_;',
 'separator_exponent': b'<?php return 1e_2;',
 'separator_fraction': b'<?php return 1._5;',
 'separator_prefix': b'<?php return 0x_1;'}
rows=[]
for name,(src,expected) in cases.items():
    path=work/(name+'.php');path.write_bytes(src)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr,expected))
    if oracle:print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        (out/'numeric-literals-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout or b.stderr!=expected:raise RuntimeError(row)
    print('NUMERIC_LITERAL',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,src in negative.items():
    path=work/('reject-'+name+'.php');path.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or b'compile error' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('NUMERIC_LITERAL_REJECTION',name,'PASS (both modes)',flush=True)
print('NUMERIC_LITERAL_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('NUMERIC_LITERAL_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_NUMERIC_LITERALS: PASS')
