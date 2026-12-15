#!/usr/bin/env python3
"""PHP-only lifecycle expectations for future semantic COW integration."""
import json
import subprocess
import sys
from pathlib import Path
out, php = map(Path, sys.argv[1:3])
work = out/'table-links-oracle'
work.mkdir()
cases = {
    'table_share_is_not_element_duplication': ('$a=[10];$r=&$a[0];$b=$a;unset($r);$b[0]=20;echo $a[0],":",$b[0];','10:20'),
    'separation_retains_active_alias': ('$a=[10,0];$r=&$a[0];$b=$a;$b[1]=1;unset($r);$b[0]=20;echo $a[0],":",$b[0];','20:20'),
    'destroy_separated_table': ('$a=[10,0];$r=&$a[0];$b=$a;$b[1]=1;unset($r,$b);$c=$a;$c[0]=20;echo $a[0],":",$c[0];','10:20'),
    'replace_binding': ('$a=[10];$x=20;$r=&$a[0];$a[0]=&$x;$x=30;echo $r,":",$a[0];','10:30'),
    'nested_shared_table': ('$c=[10,0];$r=&$c[0];$a=[$c];$b=$a;unset($r,$c);$b[0][0]=20;echo $a[0][0],":",$b[0][0];','10:20'),
    'object_retains_separated_table': ('gc_disable();$a=[10,0];$r=&$a[0];$o=new stdClass();$o->a=$a;$o->a[1]=1;$o->self=$o;unset($r,$o);$b=$a;$b[0]=20;echo $a[0],":",$b[0];','20:20'),
    'collected_object_releases_table': ('gc_disable();$a=[10,0];$r=&$a[0];$o=new stdClass();$o->a=$a;$o->a[1]=1;$o->self=$o;unset($r,$o);gc_collect_cycles();$b=$a;$b[0]=20;echo $a[0],":",$b[0];','10:20'),
}
rows=[]
for name,(body,expected) in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    r=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(p)],capture_output=True,timeout=30)
    row=dict(case=name,expected=expected,exit=r.returncode,stdout=r.stdout.hex(),stderr=r.stderr.hex())
    rows.append(row)
    (out/'table-links-oracle.json').write_text(json.dumps(rows,indent=2)+'\n')
    if r.returncode or r.stderr or r.stdout!=expected.encode():raise RuntimeError(row)
    print('TABLE_LINKS_ORACLE',name,'PASS')
print('TABLE_LINKS_ORACLE_CASES:',len(rows))
print('TABLE_LINKS_PHP_ORACLE: PASS (PHP only)')
