#!/usr/bin/env python3
"""Differential coverage of exclusive and shared parent paths, both representations."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'exclusive-paths';work.mkdir()
cases={
 'unique-bytes':"function make(){ $s='a';$s.=$s;return [[$s]]; }$a=make();$a[0][0][1]='z';$a[0][0][3]='x';return $a[0][0]==='az x';",
 'shared-bytes':"$a=[['ab']];$b=$a;$b[0][0][1]='z';return $a[0][0]==='ab' && $b[0][0]==='az';",
 'shared-child':"$a=[['ab']];$b=$a[0];$a[0][0][1]='z';return $b[0]==='ab' && $a[0][0]==='az';",
 'shared-string':"$a=[['ab']];$b=$a[0][0];$a[0][0][1]='z';return $b==='ab' && $a[0][0]==='az';",
 'property-alias':"$o=new stdClass();$o->a=[['ab']];$r=&$o->a;$r[0][0][1]='z';return $o->a[0][0]==='az';",
 'scalar-replacement':"$a=[[1,2]];$a[0][1]=false;$a[0][0]='x';return $a[0]===['x',false];",
 'scalar-update':"$a=[[1,2]];$a[0][1]++;$a[0][0]--;return $a[0]===[0,3];",
 'scalar-concat':"$a=['x'=>['y'=>'ab']];$a['x']['y'].='z';return $a['x']['y']==='abz';",
 'unset-append':"$a=[[1,2,3]];unset($a[0][2]);$a[0][]=4;return $a[0]===[0=>1,1=>2,3=>4];",
 'unset-middle':"$a=[[1,2,3]];unset($a[0][1]);return $a[0]===[0=>1,2=>3];",
 'unset-shared':"$a=[[1,2,3]];$b=$a;unset($a[0][1]);return count($a[0])===2 && $b[0][1]===2;",
 'missing-parent':"$a=[];$a[0][1]=2;return $a[0][1]===2;",
 'identity-preservation':"$o=new stdClass();$o->v=9;$a=[[$o,1]];$a[0][1]=2;unset($a[0][1]);$p=$a[0][0];return $p===$o && $p->v===9;",
 'structural-replacement':"$a=[[1]];$a[0][0]=[2];return $a[0][0][0]===2;",
 'segment-shared-block':"$a=[];for($i=0;$i<257;$i++){$a[]=['ab'];}$b=$a;$a[256]=['xy'];$a[0][0][1]='z';return $b[0][0]==='ab' && $a[0][0]==='az' && $a[256][0]==='xy';",
 'snapshot':"$a=[['ab']];foreach($a as $v){$a[0][0][1]='z';return $v[0]==='ab' && $a[0][0]==='az';}return false;",
}
for name,body in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=b'boolean:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode or b.stdout or b.stderr!=a.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        with (out/'exclusive-paths-differential.jsonl').open('a') as f:f.write(json.dumps(dict(case=name,mode=mode,php_return=a.stderr.hex(),rust_return=b.stderr.hex()))+'\n')
print('EXCLUSIVE_PATHS_ORACLE_CASES:',len(cases))
if not oracle:print('EXCLUSIVE_PATHS_DIFFERENTIAL_EXECUTIONS:',2*len(cases));print('NATIVE_EXCLUSIVE_PATHS: PASS')
