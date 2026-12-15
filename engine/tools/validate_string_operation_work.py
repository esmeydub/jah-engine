#!/usr/bin/env python3
"""Parity below the cumulative input-byte budget; rejection above it."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'string-operation-work';work.mkdir()
pre="$s='0';for($i=0;$i<20;$i++){$s.=$s;}"
frame="function f($s){return $s+1;}"+pre
cases={
 'unary_boundary':pre+'for($i=0;$i<63;$i++){$v=+$s;}return $v===0;',
 'binary_boundary':pre+'for($i=0;$i<31;$i++){$v=$s+$s;}return $v===0;',
 'complement':pre+'for($i=0;$i<63;$i++){$v= ~$s;}return (bool)$v;',
 'pair_boundary':pre+'for($i=0;$i<31;$i++){$v=$s|$s;}return $v===$s;',
 'shared':pre+'for($i=0;$i<31;$i++){$v=$s+$s;}$v= ~$s;return (bool)$v;',
 'frame':frame+'for($i=0;$i<63;$i++){$v=f($s);}return $v===1;',
 'other_budgets':pre+'for($i=0;$i<63;$i++){$v=+$s;}return $v===0 && $s===$s && (int)$s===0;',
 'lazy':pre+'for($i=0;$i<100;$i++){$v=false && ($s+$s);$a=2**3;$b=1<<2;}return !$v && $a===8 && $b===4;',
 'alias':"$a='12';$b=&$a;$c=$a;$b+=3;return $a===15 && $c==='12';",
 'binary_alias': '$a="\\xf0\\x55";$b=$a;$c=&$b;$c|="\\x0f";return $a==="\\xf0\\x55" && $b==="\\xff\\x55";',
}
for i,(s,n) in enumerate([('0',0),('1',1),('2',2),('7',7),('012',12),(' 3 ',3),('+4',4),('5.0',5),('6e0',6),('-2',-2),('-0',0)]):
    for j,(expr,expected) in enumerate([(f'$a+3',n+3),(f'3+$a',3+n),(f'$a-3',n-3),(f'$a*3',n*3),(f'$a%3',n%3 if n>=0 else -(abs(n)%3)),(f'$a&3',n&3),(f'3|$a',3|n),(f'$a^3',n^3),(f'$a<<2',n<<2),(f'$a>>1',n>>1),(f'+$a',n),(f'-$a',-n)]):
        cases[f'numeric-{i}-{j}']=f"$a='{s}';return ({expr})=={expected};"
negative={
 'unary':pre+'for($i=0;$i<64;$i++){$v=+$s;}return true;',
 'binary':pre+'for($i=0;$i<32;$i++){$v=$s+$s;}return true;',
 'complement':pre+'for($i=0;$i<64;$i++){$v= ~$s;}return true;',
 'pair':pre+'for($i=0;$i<32;$i++){$v=$s^$s;}return true;',
 'mixed':pre+'for($i=0;$i<31;$i++){$v=$s+$s;}$v= ~$s;return $s%3;',
 'frame':frame+'for($i=0;$i<64;$i++){$v=f($s);}return true;',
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
        (out/'string-operation-work-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('STRING_OPERATION_WORK',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,body in negative.items():
    p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or b'ResourceLimit' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('STRING_OPERATION_WORK_REJECTION',name,'PASS (both modes)',flush=True)
print('STRING_OPERATION_WORK_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('STRING_OPERATION_WORK_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_STRING_OPERATION_WORK: PASS')
