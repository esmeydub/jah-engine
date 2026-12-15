#!/usr/bin/env python3
"""Exact byte-level PHP oracle for simple dimension assignment and binary string writes."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'dimension-assign';work.mkdir()
cases={}
def add(name,body):cases[name]=body
# Byte-level oracle and semantic contrasts between string offsets and array keys.
for n,raw in enumerate([b'a',b'a0b',b'\x00\xff\xc3\xa9',b'0123456789']):
    literal='"'+''.join(f'\\x{x:02x}' for x in raw)+'"'
    for i in range(-len(raw),len(raw)+3):
        pos=i if i>=0 else len(raw)+i
        result=bytearray(raw)
        if pos>=len(result):result.extend(b' '*(pos+1-len(result)))
        result[pos]=0xff
        expected='"'+''.join(f'\\x{x:02x}' for x in result)+'"'
        for j,k in enumerate([str(i),f"'{i}'",f"'{('-' if i<0 else '+')}00{abs(i)}'",f'"\\t{i} "']):
            add(f'write-{n}-{i}-{j}',f'$s={literal};$b=$s;$k={k};$s[$k]="\\xff";return $s==={expected} && $b==={literal};')
add('empty',"$s='';$s[3]='x';$s[4]='y';return $s==='   xy';")
add('scalar',"$s='abc';$s[0]=0;$s[1]=9;$s[2]=true;return $s==='091';")
add('alias',"$s='ab';$r=&$s;$b=$s;$r[0]='x';$s[3]='z';return $r==='xb z' && $b==='ab';")
add('nested',"$a=['x'=>['ab']];$b=$a;$b['x'][0][-1]='z';return $a['x'][0]==='ab' && $b['x'][0]==='az';")
add('property',"$o=new stdClass();$o->s='ab';$p=$o;$r=&$o->s;$b=$r;$p->s[0]='x';return $r==='xb' && $o->s==='xb' && $b==='ab';")
add('property_path',"$o=new stdClass();$o->a=['ab'];$b=$o->a;$o->a[0][3]='z';return $b[0]==='ab' && $o->a[0]==='ab z';")
add('property_missing',"$o=new stdClass();$o->a[1][2]='z';return $o->a[1][2]==='z';")
add('array_keys',"$a=[];$a['01']='x';$a[1]='y';$a[true]='z';$a[null]='q';return count($a)===3 && $a['01']==='x' && $a[1]==='z' && $a['']==='q';")
add('key_once',"function k(&$n){$n++;return 1;}$n=0;$s='ab';$s[k($n)]='z';return $s==='az' && $n===1;")
add('frame_alias',"function f(&$s){$s[0]='z';}$s='ab';$b=$s;f($s);return $s==='zb' && $b==='ab';")
add('rhs_snapshot',"$s='abc';$s[0]=$s[2];return $s==='cbc';")
add('same_byte',"$s='a';$s[3]=$s;return $s==='a  a';")
add('root_null',"$a=null;$a[0][1]='a';return $a[0][1]==='a';")
add('upper_limit',"$s='';$s[1048575]='z';return $s[-1]==='z' && $s[0]===' ';")
pre="$s='a';for($i=0;$i<20;$i++){$s.=$s;}"
add('budget',pre+"for($i=0;$i<63;$i++){$t=$s;$t[0]='z';}return $s[0]==='a' && $t[0]==='z';")
negative={
 'negative_missing':("$s='a';$s[-2]='x';",'MissingStringOffset'),
 'minimum':("$s='a';$s[-9223372036854775807-1]='x';",'MissingStringOffset'),
 'oversize':("$s='a';$s[1048576]='x';",'ResourceLimit'),
 'maximum':("$s='a';$s[9223372036854775807]='x';",'ResourceLimit'),
 'empty_rhs':("$s='a';$s[0]='';",'UnsupportedOperands'),
 'multi_rhs':("$s='a';$s[0]='ab';",'UnsupportedOperands'),
 'bool':("$s='a';$s[true]='x';",'UnsupportedOperands'),
 'float':("$s='a';$s[0.0]='x';",'UnsupportedOperands'),
 'float_rhs':("$s='a';$s[0]=1.0;",'UnsupportedOperands'),
 'prefix':("$s='a';$s['0x']='x';",'UnsupportedOperands'),
 'append':("$s='a';$s[]='x';",'StringAppend'),
 'compound':("$s='a';$s[0].='x';",'UnsupportedOperands'),
 'update':("$s='a';$s[0]++;",'UnsupportedOperands'),
 'nested_string':("$s='a';$s[0][0]='x';",'UnsupportedOperands'),
 'coalesce_miss':("$s='a';$s[2]??='x';",'UnsupportedOperands'),
 'budget':(pre+'for($i=0;$i<64;$i++){$t=$s;$t[0]=\'z\';}return true;','ResourceLimit'),
}
rows=[]
for name,body in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=b'boolean:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        (out/'dimension-assign-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('DIMENSION_ASSIGN',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(body,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or marker.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('DIMENSION_ASSIGN_REJECTION',name,'PASS (both modes)',flush=True)
print('DIMENSION_ASSIGN_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('DIMENSION_ASSIGN_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_DIMENSION_ASSIGN: PASS')
