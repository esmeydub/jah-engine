#!/usr/bin/env python3
"""Typed and byte-exact differential contracts for statement string updates."""
import json, struct, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'string-update';work.mkdir()
def rec(v):
    if isinstance(v,bool):return b'boolean:'+str(int(v)).encode()+b'\n'
    if isinstance(v,int):return b'integer:'+str(v).encode()+b'\n'
    if isinstance(v,float):return b'double:'+struct.pack('>d',v).hex().encode()+b'\n'
    if isinstance(v,bytes):return b'string:'+str(len(v)).encode()+b':'+v.hex().encode()+b'\n'
    raise TypeError(v)
import itertools
cases={}
def add(name,src,v,stdout=b''):
    cases[name]=('<?php '+src,v,stdout)
# Boundary and type contracts, including numeric recognition before carry.
for name,expr,x in [('integer','2',2),('padded','002',2),('negative','-2',-2),('plus','+2',2),('white',' 2 ',2),('decimal','2.0',2.0),('exponent','2e0',2.0),('fraction','.5',.5),('zero','-0.0',-0.0),('max','9223372036854775807',2**63-1),('min','-9223372036854775808',-2**63),('overflow','9223372036854775808',float(2**63)),('infinity','1e9999',float('inf')),('underflow','-1e-9999',-0.0),('zero_exp','0e9999',0.0),('long_zero','0'*16000+'2',2)]:
    for direction in (1,-1):
        result=x+direction
        if isinstance(result,int) and not -2**63<=result<2**63:result=float(result)
        op='++' if direction==1 else '--'
        for prefix in (True,False):
            statement=op+'$a' if prefix else '$a'+op
            add(f'{name}_{direction}_{prefix}',f'$a="{expr}";{statement};return $a;',result)
# Enumerate representative rollover/case/digit combinations independently.
# Avoid e/E to keep generated nonnumeric strings outside exponent syntax.
for length in (1,2,3):
    for tup in itertools.product('09azAZ',repeat=length):
        s=''.join(tup)
        if s.isdigit():result=int(s)+1
        else:
            t=list(s);carry=True
            for i in range(len(t)-1,-1,-1):
                if t[i] in '9zZ':t[i]={'9':'0','z':'a','Z':'A'}[t[i]]
                else:t[i]=chr(ord(t[i])+1);carry=False;break
            if carry:t.insert(0,{'9':'1','z':'a','Z':'A'}[s[0]])
            result=''.join(t).encode()
        add('carry_'+s,f'$a="{s}";$a++;return $a;',result)
add('numeric_exponent_first','$a="9e9";$a++;return $a;',9000000001.0)
add('prefix_nonnumeric','$a="2x";$a++;return $a;',b'2y')
add('hex_text','$a="0x10";$a++;return $a;',b'0x11')
add('null_prefix','$a=null;++$a;return $a;',1)
add('null_postfix','$a=null;$a++;return $a;',1)
add('cow','$a="Z9";$b=$a;$a++;echo $b;return $a;',b'AA0',b'Z9')
add('alias','$a="zz";$b=&$a;$b++;return $a;',b'aaa')
add('property_alias','$o=new stdClass();$o->a="9Z";$r=&$o->a;++$r;return $o->a;',b'10A')
add('reference_call','function f(&$a){$a++;}$a="z";f($a);return $a;',b'aa')
add('array_copy','$a=["z"];$b=$a[0];$b++;echo $a[0];return $b;',b'aa',b'z')
add('general_null','$unused=[];$a=null;$a++;return $a;',1)
add('for_update','$a="a";for($i=0;$i<26;$i++,$a++){}return $a;',b'aa')
add('do_update','$a="2";do{$a--;}while($a>0);return $a;',0)
add('long_carry','$a="'+'z'*16000+'";$a++;return $a;',b'a'*16001)
add('unreached_warning','$a=true;if(false){$a++;}return $a;',True)
add('postfix_expression','$a="z";$b=$a++;echo $a;return $b;',b'z',b'aa')
negative={
 'bool_inc':('$a=true;$a++;','UnsupportedOperands'),
 'bool_dec':('$a=false;$a--;','UnsupportedOperands'),
 'null_dec':('$a=null;$a--;','UnsupportedOperands'),
 'empty_inc':('$a="";$a++;','UnsupportedOperands'),
 'empty_dec':('$a="";$a--;','UnsupportedOperands'),
 'punctuation':('$a="a!";$a++;','UnsupportedOperands'),
 'space':('$a="a ";$a++;','UnsupportedOperands'),
 'unicode':('$a="é";$a++;','UnsupportedOperands'),
 'binary':(r'$a="a\0";$a++;','UnsupportedOperands'),
 'text_decrement':('$a="abc";$a--;','UnsupportedOperands'),
 'array':('$a=[];$a++;','UnsupportedValue'),
 'object':('$a=new stdClass();$a++;','UnsupportedValue'),
 'undefined':('$a++;','UndefinedSlot'),
 'expression':('$a=1;return ++$a++;','compile error'),
 'element':('$a=[1];$a[]++;','compile error'),
 'property':('$o=new stdClass();$o->a=1;$o->a->b++;','compile error'),
 'cumulative':('$s="'+'a'*32768+'";for($i=0;$i<2048;$i++){$a=$s;$a++;}','ResourceLimit'),
 'cumulative_frames':('function f($a){$a++;}$s="'+'a'*32768+'";for($i=0;$i<2048;$i++){f($s);}','ResourceLimit'),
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
        (out/'string-update-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('STRING_UPDATE',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(src,expected) in negative.items():
    path=work/('reject-'+name+'.php');path.write_text('<?php '+src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or expected.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr,expected))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('STRING_UPDATE_REJECTION',name,'PASS (both modes)',flush=True)
print('STRING_UPDATE_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('STRING_UPDATE_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_STRING_UPDATE: PASS')
