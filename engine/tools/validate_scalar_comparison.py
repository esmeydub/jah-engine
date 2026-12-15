#!/usr/bin/env python3
"""Exact typed comparison on the int/float/bool/null domain."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'scalar-comparison';work.mkdir()
# Independent expected results: ordinary ordering, rounded mixed comparison,
# truth conversion when either operand is bool/null, and unordered NaN.
pairs=[('int_low','1','2',-1),('int_equal','2','2',0),('int_high','3','2',1),('int_negative','-5','-2',-1),('int_boundary','9223372036854775807','9223372036854775806',1),('mixed_equal','2','2.0',0),('mixed_low','2','2.5',-1),('mixed_high','2.5','2',1),('mixed_rounded','9223372036854775807','9223372036854775807.0',0),('float_low','-0.5','0.5',-1),('float_zero','-0.0','0.0',0),('float_high','4.5','4.0',1),('inf','2**1024','1',1),('inf_equal','2**1024','2**1024',0),('neg_inf','-(2**1024)','-1',-1),('nan_left','(-1.0)**0.5','0',None),('nan_right','0','(-1.0)**0.5',None),('nan_both','(-1.0)**0.5','(-1.0)**0.5',None),('null_null','null','null',0),('null_negative','null','-1',-1),('null_zero','null','0',0),('zero_null','0.0','null',0),('null_float','null','0.5',-1),('true_negative','true','-1',0),('false_negative','false','-1',-1),('negative_false','-1','false',1),('bools','true','false',1),('false_null','false','null',0),('nan_false','(-1.0)**0.5','false',1),('nan_true','(-1.0)**0.5','true',0)]
ops=['==','!=','<>','<','<=','>','>=','<=>']
def typed(v):return ('boolean:'+str(int(v)) if isinstance(v,bool) else 'integer:'+str(v)).encode()+b'\n'
cases={}
for name,a,b,order in pairs:
    wanted=[order==0,order!=0,order!=0,order is not None and order<0,order is not None and order<=0,order is not None and order>0,order is not None and order>=0,1 if order is None else order]
    for idx,(op,value) in enumerate(zip(ops,wanted)):
        cases[f'{name}_{idx}']=(f'<?php $a={a};$b={b};return $a {op} $b;',value,b'')
cases.update({
 'precedence_add':('<?php return 1+2 == 3;',True,b''),
 'precedence_rel':('<?php return 1<2 == true;',True,b''),
 'precedence_bits':('<?php return (1 | 2) == 3;',True,b''),
 'precedence_logic':('<?php return 2<=>1 && false;',False,b''),
 'strict_distinct':('<?php return 1 == 1.0 && 1 !== 1.0;',True,b''),
 'alias':('<?php $a=1;$r=&$a;$r=2;return $a==2.0;',True,b''),
 'array_value':('<?php $a=[2];return $a[0]<=>3;',-1,b''),
 'property':('<?php $o=new stdClass();$o->x=2;return $o->x<>3;',True,b''),
 'call_once':('<?php function f(&$x){$x++;echo $x;return 2;} $a=0;return f($a)==2.0;',True,b'1'),
 'lazy':('<?php return false && ("1"==1);',False,b''),
 'general_route':('<?php $unused=[];return 1<=>2;',-1,b''),
 'ternary':('<?php return 1==1.0 ? 4 : 5;',4,b''),
 'numeric_string':('<?php return "1"==1;',True,b''),
 'string_pair':('<?php return "1"<>"2";',True,b''),
 'bool_string':('<?php return false=="0";',True,b''),
 'null_string':('<?php return null<=>"";',0,b''),
 'array':('<?php return [1]==[1];',True,b''),
 'parentheses':('<?php return (1==1)==true;',True,b''),
})
cases["object_null"]=('<?php $o=new stdClass();return $o<>null;',True,b'')
cases['float_text']=('<?php return 1.0=="word";',False,b'')
negative={
 'object_numeric':('$o=new stdClass();return $o<>1;','UnsupportedValue'),
 'undefined':('return $missing==1;','UndefinedSlot'),
 'chain_eq':('return 1==2!=3;','compile error'),
 'chain_spaceship':('return 1<=>2<=>3;','compile error'),
 'chain_mixed':('return 1===2<=>3;','compile error'),
 'missing':('return 1<>;','compile error'),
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
            (out/'scalar-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n');raise RuntimeError(row)
    print('SCALAR_COMPARISON',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
(out/'scalar-comparison-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('SCALAR_COMPARISON_REJECTION',name,'PASS (both modes)',flush=True)
print('SCALAR_COMPARISON_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('SCALAR_COMPARISON_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_SCALAR_COMPARISON: PASS')
