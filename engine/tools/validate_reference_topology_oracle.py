#!/usr/bin/env python3
"""PHP-only reference semantics corpus; not an engine differential or coverage claim."""
import json
import subprocess
import sys
from pathlib import Path

out, php = map(Path, sys.argv[1:3])
work = out / 'reference-topology-oracle'
work.mkdir()
cases = {
    'active_alias': ('$a=[10];$r=&$a[0];$b=$a;$b[0]=20;echo $a[0],":",$r,":",$b[0];', '20:20:20'),
    'single_after_unset': ('$a=[10];$r=&$a[0];unset($r);$b=$a;$b[0]=20;echo $a[0],":",$b[0];', '10:20'),
    'single_after_rebind': ('$a=[10];$r=&$a[0];$x=7;$r=&$x;$b=$a;$b[0]=20;echo $a[0],":",$b[0],":",$r;', '10:20:7'),
    'two_positions': ('$a=[10];$a[1]=&$a[0];$b=$a;$b[0]=20;echo $a[0],":",$a[1],":",$b[1];', '20:20:20'),
    'nested_active': ('$a=[[10]];$r=&$a[0][0];$b=$a;$b[0][0]=20;echo $a[0][0],":",$r;', '20:20'),
    'nested_single': ('$a=[[10]];$r=&$a[0][0];unset($r);$b=$a;$b[0][0]=20;echo $a[0][0],":",$b[0][0];', '10:20'),
    'property_link': ('$a=[10];$o=new stdClass();$o->x=&$a[0];$b=$a;$b[0]=20;echo $a[0],":",$o->x;', '20:20'),
    'property_unset': ('$a=[10];$o=new stdClass();$o->x=&$a[0];unset($o->x);$b=$a;$b[0]=20;echo $a[0],":",$b[0];', '10:20'),
    'copy_then_unset': ('$a=[10];$r=&$a[0];$b=$a;unset($r);$b[0]=20;echo $a[0],":",$b[0];', '10:20'),
    'separate_then_unset': ('$a=[10,1];$r=&$a[0];$b=$a;$b[1]=2;unset($r);$b[0]=20;echo $a[0],":",$b[0];', '20:20'),
    'remove_element_keeps_alias': ('$a=[10];$r=&$a[0];unset($a[0]);$a[0]=20;echo $r,":",$a[0];', '10:20'),
    'param_link_after_return': ('function f(&$x){$x=11;}$a=[10];f($a[0]);$b=$a;$b[0]=20;echo $a[0],":",$b[0];', '11:20'),
    'self_reference': ('$a=[0];$a[0]=&$a;$b=$a;$b[1]=20;echo isset($a[1])?1:0,":",$b[0][0][0][1]??0,":",$b[1];', '0:0:20'),
    'uncollected_cycle_keeps_link': ('gc_disable();$a=[10];$o=new stdClass();$o->self=$o;$o->x=&$a[0];unset($o);$b=$a;$b[0]=20;echo $a[0],":",$b[0];', '20:20'),
    'collected_cycle_releases_link': ('gc_disable();$a=[10];$o=new stdClass();$o->self=$o;$o->x=&$a[0];unset($o);gc_collect_cycles();$b=$a;$b[0]=20;echo $a[0],":",$b[0];', '10:20'),
    'mixed_key': ('$a=["x"=>10];$r=&$a["x"];$b=$a;$b["x"]=20;echo $a["x"],":",$r;', '20:20'),
    'single_link_collapse_other_segment': ('$a=array_fill(0,257,0);$r=&$a[0];unset($r);$b=$a;$b[256]=1;$r=&$a[0];$b[0]=20;echo $a[0],":",$r,":",$b[0],":",$b[256];', '0:0:20:1'),
    'segment_boundary_semantics': ('$a=array_fill(0,257,0);$r=&$a[0];$b=$a;$b[256]=1;unset($r);$b[0]=20;echo $a[0],":",$b[0],":",$a[256],":",$b[256];', '20:20:0:1'),
}
rows = []
for name, (body, expected) in cases.items():
    source = work / (name + '.php')
    source.write_text('<?php ' + body + '\n')
    a = subprocess.run([str(php), '-n', '-d', 'error_reporting=-1', str(source)], capture_output=True, timeout=30)
    row = dict(case=name, exit=a.returncode, expected=expected, stdout=a.stdout.hex(), stderr=a.stderr.hex())
    rows.append(row)
    (out / 'reference-topology-oracle.json').write_text(json.dumps(rows, indent=2) + '\n')
    if a.returncode or a.stderr or a.stdout != expected.encode():
        raise RuntimeError(row)
    print('REFERENCE_TOPOLOGY_ORACLE', name, 'PASS')
print('REFERENCE_TOPOLOGY_PHP_ORACLE_CASES:', len(rows))
print('REFERENCE_TOPOLOGY_PHP_ORACLE: PASS (PHP only; not native element aliases)')
