#!/usr/bin/env python3
"""Compare explicit Rust storage scenarios to PHP source, not PHP parser parity."""
import json
import subprocess
import sys
from pathlib import Path
out, php = map(Path, sys.argv[1:3])
probe = Path(sys.argv[3]) if len(sys.argv) == 4 else None
work = out / 'registered-cow'
work.mkdir()
# Build equal logical tables in both engines. Reference-containing operations
# are explicitly driven by the Rust probe, not parsed from these PHP programs.
base = '$a=array_fill(0,257,0);$a[0]=10;$r=&$a[0];'
cases = {
    'active': ('$b=$a;$b[0]=20;echo $a[0],":",$r,":",$b[0];','20:20:20'),
    'single': ('unset($r);$b=$a;$b[0]=20;echo $a[0],":",$b[0];','10:20'),
    'copy_then_unset': ('$b=$a;unset($r);$b[0]=20;echo $a[0],":",$b[0];','10:20'),
    'split_then_unset': ('$b=$a;$b[256]=1;unset($r);$b[0]=20;echo $a[0],":",$b[0],":",$a[256],":",$b[256];','20:20:0:1'),
    'collapse_other_block': ('unset($r);$b=$a;$b[256]=1;$a[0]=20;echo $a[0],":",$b[0],":",$b[256];','20:10:1'),
    'destroy_split': ('$b=$a;$b[256]=1;unset($r,$b);$c=$a;$c[0]=20;echo $a[0],":",$c[0];','10:20'),
    'two_locations': ('$a[1]=&$a[0];unset($r);$b=$a;$b[0]=20;echo $a[0],":",$a[1],":",$b[1];','20:20:20'),
    'retained': ('gc_disable();$o=new stdClass();$o->a=$a;$o->a[256]=1;$o->self=$o;unset($r,$o);$c=$a;$c[0]=20;echo $a[0],":",$c[0];','20:20'),
    'collected': ('gc_disable();$o=new stdClass();$o->a=$a;$o->a[256]=1;$o->self=$o;unset($r,$o);gc_collect_cycles();$c=$a;$c[0]=20;echo $a[0],":",$c[0];','10:20'),
}
rows=[]
for case,(body,expected) in cases.items():
    p=work/(case+'.php');p.write_text('<?php '+base+body+'\n')
    commands=[('php',[str(php),'-n','-d','error_reporting=-1',str(p)])]
    if probe:
        commands.extend((mode,[str(probe),'semantic',mode,case]) for mode in ('contiguous','segmented'))
    for mode,cmd in commands:
        r=subprocess.run(cmd,capture_output=True,timeout=30)
        row=dict(case=case,mode=mode,expected=expected,exit=r.returncode,stdout=r.stdout.hex(),stderr=r.stderr.hex());rows.append(row)
        (out/'registered-cow.json').write_text(json.dumps(rows,indent=2)+'\n')
        if r.returncode or r.stderr or r.stdout!=expected.encode():raise RuntimeError(row)
        print('REGISTERED_COW',case,mode,'PASS')
print('REGISTERED_COW_PHP_CASES:',len(cases))
print('REGISTERED_COW_NATIVE_SCENARIOS:',len(rows)-len(cases))
print('REGISTERED_COW_DIFFERENTIAL: PASS (explicit storage, not PHP VM)' if probe else 'REGISTERED_COW_PHP_EXPECTATIONS: PASS (PHP only)')
