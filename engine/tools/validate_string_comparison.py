#!/usr/bin/env python3
"""Independent string comparison cases for PHP 8.4, both array modes."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'string-comparison';work.mkdir()
# Independent ordering expectations; both orientations and every operator.
pairs = [
 ('binary','"a\\0z"','"a\\0a"',1), ('high_byte','"\\xff"','"\\x80"',1),
 ('empty_nul','""','"\\0"',-1), ('prefix','"1\\0"','"1"',1),
 ('case','"A"','"a"',-1), ('unicode','"\\xc3\\xa9"','"z"',1),
 ('lexical','"01x"','"1"',-1), ('hex','"0x10"','"16"',-1),
 ('numeric','"2"','"10"',-1), ('leading_zeros','"0002"','"2.0"',0),
 ('white','" +02\\r\\n"','"2.0"',0), ('controls','"\\v2\\f"','"2"',0),
 ('dot_left','".5"','"5e-1"',0), ('dot_right','"5."','"5"',0),
 ('plus_exp','"1E+2"','"100"',0), ('minus_zero','"-0"','"-0.0"',0),
 ('zero_exponent','"0e9999"','"-0.0"',0), ('underflow','"1e-9999"','"0"',0),
 ('invalid_exp','"1e+"','"1"',1), ('separator','"1_0"','"10"',1),
 ('invalid_space','"1 2"','"12"',-1), ('non_ascii_space','"\\xc2\\xa02"','"2"',1),
 ('empty_numeric','""','"0"',-1), ('precision','"9007199254740993"','"9007199254740992"',1),
 ('boundary','"9223372036854775807"','"9223372036854775808"',-1),
 ('overflow_rounding','"9223372036854775808"','"9223372036854775809"',-1),
 ('neg_overflow','"-9223372036854775809"','"-9223372036854775810"',-1),
 ('min_trailing','"-9223372036854775808 "','"-9223372036854775808"',-1),
 ('long_exponent','"10000000000000000000e-20"','"1"',1),
 ('infinity','"1e9999"','"2e9999"',-1), ('neg_infinity','"-1e9999"','"-2e9999"',-1),
 ('numeric_inf','"1e9999"','"0"',1), ('same_inf','"1e9999"','"1e9999"',0),
 ('bool_zero','false','"0"',0), ('bool_zeros','true','"00"',0),
 ('bool_nul','false','"\\0"',-1), ('bool_empty','false','""',0),
 ('null_zero','null','"0"',-1), ('null_empty','null','""',0),
 ('null_nul','null','"\\0"',-1), ('int_decimal','10','"2x"',-1),
 ('int_numeric','10','"2"',1), ('int_boundary','9223372036854775807','"9223372036854775808"',0),
 ('int_min','(-9223372036854775807-1)','"-9223372036854775808x"',-1),
 ('float_decimal','0.5','".5"',0), ('float_int','2.0','"3"',-1),
 ('float_inf','2**1024','"2e9999"',0), ('nan','(-1.0)**0.5','"1"',None),
]
ops=['==','!=','<>','<','<=','>','>=','<=>']
def typed(v):return ('boolean:'+str(int(v)) if isinstance(v,bool) else 'integer:'+str(v)).encode()+b'\n'
cases={}
for name,a,b,order in pairs:
    for suffix,left,right,ordr in [('ab',a,b,order),('ba',b,a,None if order is None else -order)]:
        wanted=[ordr==0,ordr!=0,ordr!=0,ordr is not None and ordr<0,ordr is not None and ordr<=0,ordr is not None and ordr>0,ordr is not None and ordr>=0,1 if ordr is None else ordr]
        for i,(op,value) in enumerate(zip(ops,wanted)):
            cases[f'{name}_{suffix}_{i}']=(f'<?php $a={left};$b={right};return $a {op} $b;',value,b'')
cases.update({
 'alias':('<?php $a="01";$b=$a;$r=&$b;$r="1.0";return $a==$b && $a!==$b;',True,b''),
 'property':('<?php function f($v){return $v==2;} $o=new stdClass();$o->x="02";return f($o->x);',True,b''),
 'array':('<?php $a=[" 2 "];return $a[0]==2.0;',True,b''),
 'lazy':('<?php return false && (1.0=="word");',False,b''),
 'call_once':('<?php function f(&$x){$x++;echo $x;return "02";} $a=0;return f($a)==2;',True,b'1'),
 'large_zero_prefix':('<?php $s="'+('0'*16000)+'2";return $s==2;',True,b''),
 'strict':('<?php return "01"=="1" && "01"!=="1";',True,b''),
 'arithmetic_supported':('<?php return "2"+1;',3,b''),
 'array_scalar':('<?php return ["1"]=="1";',False,b''),
 'ternary':('<?php return "2"<"10" ? 4 : 5;',4,b''),
})
cases["object_text"]=('<?php $o=new stdClass();return $o=="1";',False,b'')
cases['float_text']=('<?php return 1.0=="word";',False,b'')
cases['text_float']=('<?php return "word"<=>1.0;',1,b'')
cases['float_prefix']=('<?php return 1.0<"1x";',True,b'')
cases['float_special_text']=('<?php return (2**1024)=="INF";',True,b'')
negative={
 'undefined':('return $missing=="1";','UndefinedSlot'),
 'chain':('return "1"=="2"=="3";','compile error'),
}
rows=[]
for name,(src,value,stdout) in cases.items():
    path=work/(name+'.php');path.write_text(src);expected=typed(value)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr,stdout,expected))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:
            (out/'string-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('STRING_COMPARISON',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'string-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('STRING_COMPARISON_REJECTION',name,'PASS (both modes)',flush=True)
print('STRING_COMPARISON_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('STRING_COMPARISON_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_STRING_COMPARISON: PASS')
