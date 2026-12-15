#!/usr/bin/env python3
"""Exact byte-level PHP oracle for ordinary and quiet string offset reads."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'string-offset';work.mkdir()
cases={}
def add(name,body):cases[name]=body
# Compare raw bytes, including NUL, UTF-8 constituent bytes and invalid UTF-8.
for n,raw in enumerate([b'a',b'a0b',b'\x00\xff\xc3\xa9',b'0123456789']):
    literal='"'+''.join(f'\\x{x:02x}' for x in raw)+'"'
    for i in range(-len(raw),len(raw)):
        keys=[str(i),f"'{i}'",f"'{('-' if i<0 else '+')}00{abs(i)}'",f'"\\t{i} "']
        for j,key in enumerate(keys):
            b=raw[i];v=f'"\\x{b:02x}"'
            add(f'read-{n}-{i}-{j}',f'$s={literal};$k={key};return $s[$k]==={v} && isset($s[$k]) && empty($s[$k])==={str(b==48).lower()} && ($s[$k]??"x")==={v};')
    for i in [-len(raw)-1,len(raw),100,-100,9223372036854775807]:
        for j,key in enumerate([str(i),f"'{i}'"]):
            add(f'absent-{n}-{i}-{j}',f'$s={literal};$k={key};return !isset($s[$k]) && empty($s[$k]) && ($s[$k]??"x")==="x";')
add('empty',"$s='';return !isset($s[0]) && empty($s[-1]) && ($s[0]??'x')==='x';")
add('minimum',"$s='a';return !isset($s[-9223372036854775807-1]) && !isset($s['-9223372036854775808']);")
add('alias',"$s='abc';$r=&$s;$b=$s;$x=$r[-1];$r='xyz';return $x==='c' && $b[0]==='a' && $r[0]==='x';")
add('paths',"$o=new stdClass();$o->s=['ab'];$a=$o->s;return $o->s[0][-1]==='b' && $a[0][0][0]==='a' && isset($o->s[0][1]);")
add('literal',"return 'abc'[1]==='b' && ('a'.'b')[-1]==='b';")
add('key_once',"function k(&$i){$i++;return 0;}$i=0;$s='a';return $s[k($i)]==='a' && $i===1;")
add('key_live',"function k(&$s){$s='b';return 0;}$s='a';return $s[k($s)]==='b';")
add('coalesce_hit',"$a='a';$a[0]??=1;return $a==='a';")
add('coalesce_lazy',"$s='a0';$s[-1]??=1/0;return $s==='a0';")
add('coalesce_nested_hit',"$s='a';$s[0][0]??=1/0;return $s==='a';")
add('coalesce_root_live',"function f(&$s){$s=[];return 7;}$s='a';$s[2]??=f($s);return $s[2]===7;")
add('short_circuit',"$s='a';return !isset($s[2],$s[1/0]) && ($s[0]??1/0)==='a';")
pre="$s='a';$k='0';for($i=0;$i<20;$i++){$k.=$k;}"
add('budget',pre+"for($i=0;$i<63;$i++){$v=$s[$k];}return $v==='a';")
add('quiet_budget',pre+"for($i=0;$i<63;$i++){$v=isset($s[$k]);}return $v;")
frame="function f($s,$k){return $s[$k];}"+pre
add('frame',frame+"for($i=0;$i<63;$i++){$v=f($s,$k);}return $v==='a';")
add('write_now_supported',"$s='a';$s[0]='b';return $s==='b';")
negative={
 'missing':("$s='a';return $s[1];",'MissingStringOffset'),
 'negative_missing':("$s='a';return $s[-2];",'MissingStringOffset'),
 'bool':("$s='a';return $s[true];",'UnsupportedOperands'),
 'float':("$s='a';return $s[0.0];",'UnsupportedOperands'),
 'prefix':("$s='a';return $s['0x'];",'UnsupportedOperands'),
 'exponent':("$s='a';return $s['0e0'];",'UnsupportedOperands'),
 'noninteger_quiet':("$s='a';return isset($s['1.0']);",'UnsupportedOperands'),
 'coalesce_miss':("$s='a';$s[2]??=1;",'UnsupportedOperands'),
 'budget':(pre+'for($i=0;$i<64;$i++){$v=$s[$k];}return true;','ResourceLimit'),
 'quiet_budget':(pre+'for($i=0;$i<64;$i++){$v=isset($s[$k]);}return true;','ResourceLimit'),
 'shared_budget':(pre+'for($i=0;$i<63;$i++){$v=$s[$k];}return +$k;','ResourceLimit'),
 'frame':(frame+'for($i=0;$i<64;$i++){$v=f($s,$k);}return true;','ResourceLimit'),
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
        (out/'string-offset-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('STRING_OFFSET',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,(body,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or marker.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('STRING_OFFSET_REJECTION',name,'PASS (both modes)',flush=True)
print('STRING_OFFSET_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('STRING_OFFSET_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_STRING_OFFSET: PASS')
