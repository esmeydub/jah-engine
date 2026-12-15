#!/usr/bin/env python3
"""Existing language subset: binding lifecycle observable behavior, not COW element parity."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'direct-links';work.mkdir()
cases={
 'rebind_twice':'$a=1;$b=2;$r=&$a;$r=3;$r=&$b;$r=4;$r=&$a;return $r===3 && $a===3 && $b===4;',
 'two_alias_groups':'$a=1;$b=&$a;$x=2;$y=&$x;$b=&$x;$b=7;return $a===1 && $y===7 && $x===7;',
 'repeat_binding':'$a=1;$b=&$a;$b=&$a;$b=7;return $a===7;',
 'clear_then_bind':'$a=1;$b=&$a;unset($b);$b=5;$c=&$b;$c=6;return $a===1 && $b===6;',
 'copy_value':'$a=1;$b=&$a;$c=$b;$b=9;return $c===1 && $a===9;',
 'copy_array':'$a=[1];$b=&$a;$c=$b;$b[0]=9;return $a[0]===9 && $c[0]===1;',
 'alias_byte_write':'$s="abc";$r=&$s;$t=$s;$r[0]="X";return $s==="Xbc" && $t==="abc";',
 'property_rebind':'$o=new stdClass();$a=1;$b=2;$o->x=&$a;$o->x=&$b;$o->x=7;return $a===1 && $b===7;',
 'property_unset':'$o=new stdClass();$a=1;$o->x=&$a;unset($o->x);$o->x=3;return $a===1 && $o->x===3;',
 'property_alias_rebind':'$o=new stdClass();$o->x=1;$r=&$o->x;$b=2;$r=&$b;$r=9;return $o->x===1 && $b===9;',
 'two_properties':'$o=new stdClass();$a=1;$o->x=&$a;$o->y=&$a;unset($o->x);$o->y=6;return $a===6;',
 'property_copy_value':'$o=new stdClass();$a=1;$o->x=&$a;$b=$o->x;$o->x=8;return $b===1 && $a===8;',
 'same_argument_twice':'function f(&$a,&$b){$a+=1;$b+=2;}$x=0;f($x,$x);f($x,$x);return $x===6;',
 'return_unbind':'function f(&$a){$b=&$a;$b+=1;return $b;}$x=0;$r=f($x);$r=9;return $x===1;',
 'return_rebind':'function f(&$a){$b=8;$a=&$b;$a+=1;return $a;}$x=0;return f($x)===9 && $x===0;',
 'return_clear':'function f(&$a,&$b){unset($a);$a=7;$b=8;}$x=1;$y=2;f($x,$y);return $x===1 && $y===8;',
 'nested_call':'function f(&$a,$n){if($n>0){$a++;f($a,$n-1);}}$x=0;f($x,10);return $x===10;',
 'property_param_return':'function f(&$a){$b=&$a;$b=5;return $b;}$o=new stdClass();$o->x=1;$r=f($o->x);$r=9;return $o->x===5;',
 'retained_property':'function f(&$a){$o=new stdClass();$o->x=&$a;return $o;}$x=1;$o=f($x);$o->x=7;return $x===7;',
 'gc_dead_property_links':'$x=1;for($i=0;$i<9000;$i++){$o=new stdClass();$o->x=&$x;$o->self=$o;unset($o);}$x=7;return $x===7;',
 'gc_saved_frames':'function g(&$r){for($i=0;$i<9000;$i++){$o=new stdClass();$o->x=&$r;$o->self=$o;unset($o);}$r=9;}function f(&$r){$a=&$r;g($a);return $a;}$x=1;return f($x)===9 && $x===9;',
}
rows=[]
for name,body in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=b'boolean:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle:print('DIRECT_LINKS_ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
        rows.append(row)
        (out/'direct-links-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('DIRECT_LINKS',name,'PASS (both modes)',flush=True)
print('DIRECT_LINKS_ORACLE_CASES:',len(cases))
if not oracle:
    print('DIRECT_LINKS_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('NATIVE_DIRECT_LINKS: PASS (existing language subset)')
