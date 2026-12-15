#!/usr/bin/env python3
"""Semantic parity below the logical budget; explicit rejection above it."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'comparison-work';work.mkdir()
pre="$s='x';for($i=0;$i<20;$i++){$s.=$s;}"
cases={
 'strict_boundary':pre+'for($i=0;$i<63;$i++){$v=$s===$s;}return $v;',
 'loose_boundary':pre+'for($i=0;$i<31;$i++){$v=$s==$s;}return $v;',
 'mixed_boundary':pre+'$a=[$s];$b=[$s];for($i=0;$i<31;$i++){$v=$s==$s;}return $a===$b;',
 'cross_frame':'function f($x){return $x===$x;}'+pre+'for($i=0;$i<63;$i++){$v=f($s);}return $v;',
 'scalar_mixed':pre+'for($i=0;$i<63;$i++){$v=$s>1;}return $v;',
 'constant_time':pre+'for($i=0;$i<100;$i++){$a=$s==true;$b=$s!==1;$c=false && ($s==$s);}return $a && $b && !$c;',
 'match':pre+'for($i=0;$i<63;$i++){$v=match($s){$s=>true,default=>false};}return $v;',
 'shared_numeric':"$a='1e9999';$b=$a;$c=$a . null;return $a==$b && $a===$c && ($b<=>$c)===0;",
 'cow':"$a='01';$b=$a;$b.='x';return $a!==$b && $a!=$b && $a==1;",
 'alias':"$a='01';$b=&$a;$c=$a;$b.='x';return $a===$b && $a!==$c && $c==1;",
}
# The same bytes may be shared or independently allocated. All supported
# comparison operators must produce the same result in either case.
for i,v in enumerate([b'',b'0',b'01',b'1e9999',b'-1e9999',b'\0\xff',b' 12 ',b'word',b'1e+',b'\xff'*64]):
    lit='"'+''.join('\\x%02x'%b for b in v)+'"'
    for j,expr in enumerate(['$a===$b','$a==$b','!($a!==$b)','!($a!=$b)','($a<=>$b)===0','!($a<$b) && !($a>$b)','$a<=$b && $a>=$b']):
        cases[f'pair-{i}-{j}']=f'$a={lit};$b=$a;$c={lit};return ({expr}) && ({expr.replace("$b","$c")});'
negative={
 'strict':pre+'for($i=0;$i<64;$i++){$v=$s===$s;}return $v;',
 'loose':pre+'for($i=0;$i<32;$i++){$v=$s==$s;}return $v;',
 'frame':'function f($x){return $x===$x;}'+pre+'for($i=0;$i<64;$i++){$v=f($s);}return $v;',
 'array':pre+'$a=[$s];$b=[$s];for($i=0;$i<31;$i++){$v=$s==$s;}$v=$a===$b;return $a===$b;',
 'object':pre+'$a=new stdClass();$b=new stdClass();$a->x=$s;$b->x=$s;for($i=0;$i<31;$i++){$v=$s==$s;}return $a==$b;',
 'numeric':pre+'for($i=0;$i<63;$i++){$v=$s>1;}return 1.5<$s;',
 'match':pre+'for($i=0;$i<64;$i++){$v=match($s){$s=>true,default=>false};}return $v;',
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
        (out/'comparison-work-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('COMPARISON_WORK',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,body in negative.items():
    p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or b'ResourceLimit' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('COMPARISON_WORK_REJECTION',name,'PASS (both modes)',flush=True)
print('COMPARISON_WORK_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('COMPARISON_WORK_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_COMPARISON_WORK: PASS')
