#!/usr/bin/env python3
"""Exact stdout/return comparison for update-control values."""
import json, subprocess, sys
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
oracle_only = '--oracle-only' in sys.argv[5:]
work = out / 'update-control'; work.mkdir()
cases = {
 'updates': b"<?php $a=12;$a+=3;$a-=5;$a*=4;$a/=2;$a%=7;return $a;",
 'increment': b"<?php $a=10;++$a;$a++;--$a;$a--;return $a;",
 'float': b"<?php $a=2.5;$a++;$a-=0.25;return $a;",
 'overflow': b"<?php $a=9223372036854775807;$a++;return $a;",
 'concat': b"<?php $s='a';$s.='b';echo $s;return $s;",
 'alias': b"<?php $a=2;$b=&$a;$b+=5;$a++;return [$a,$b];",
 'alias_call': b"<?php function f(&$x){$x+=2;return 3;}$a=4;$b=&$a;$b+=f($a);return $a;",
 'property_alias': b"<?php $o=new stdClass();$o->v=3;$a=&$o->v;$a*=4;return $o->v;",
 'for_list': b"<?php $s=0;for($i=0,$j=10;$i<5;++$i,$j-=2){if($i===2){continue;}$s+=$j;}return $s;",
 'for_break': b"<?php $j=0;for($i=0,$j=1;$i<9;$i++,$j*=2){if($i===3){break;}}return [$i,$j];",
 'do_continue': b"<?php $i=0;$s=0;do{$i++;if($i===2){continue;}$s+=$i;}while($i<4);return $s;",
 'do_once': b"<?php $i=0;do{$i++;}while(false);return $i;",
 'do_break': b"<?php $i=0;do{$i++;break;}while(1/0);return $i;",
 'elseif': b"<?php $i=3;if(false){return 1;}elseif($i===3){echo 'ok';}else if(1/0){return 2;}else{return 4;}return 9;",
 'else_if': b"<?php if(false){return 1;}else if(false){return 2;}else{return 3;}",
 'nested': b"<?php $s=0;for($i=0;$i<3;$i++){ $j=0;do{$j++;if($j===1){continue;}if($j===3){break;}$s++;}while($j<5);}return $s;",
}
for i in range(8):
    cases[f'generated-{i:02}']=f"<?php $s=0;for($i=0,$j={i+3};$i<20;$i++,$j++){{if($i%3===0){{$s+=$j;}}elseif($i%3===1){{$s-=1;}}else{{$s+=2;}}}}return $s;".encode()
cases['alphanumeric_increment']=b"<?php $a='foo';$a++;return $a;"
cases['postfix_expression']=b"<?php $a=0;return [$a++,$a];"
assert len(cases)==26
rows=[]
for name,src in cases.items():
    p=work/(name+'.php');p.write_bytes(src)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or b'Warning' in a.stdout or b'Warning' in a.stderr: raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle_only: print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        cmd=[str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())]
        b=subprocess.run(cmd,capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
        rows.append(row);(out/'update-control-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'UPDATE_CONTROL {name}: PASS (both modes)',flush=True)
if oracle_only: print('ORACLE_CASES: 26');sys.exit(0)
negative={
 'expression_increment':(b'<?php $a=0;return $a++++;',b'compile error'),
 'element_increment':(b'<?php $a=[1];$a[]++;',b'compile error'),
 'trailing_comma':(b'<?php for($i=0,;;){}',b'compile error'),
 'do_fuel':(b'<?php do{}while(true);',b'StepLimit'),
 'non_numeric_increment':(b"<?php $a='foo!';$a++;",b'UnsupportedOperands'),
 'division_zero':(b'<?php $a=1;$a/=0;',b'DivisionByZero'),
}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'UPDATE_CONTROL_REJECTION {name}: PASS (both modes)',flush=True)
print('UPDATE_CONTROL_DIFFERENTIAL_EXECUTIONS: 52')
print('UPDATE_CONTROL_REJECTION_EXECUTIONS: 12')
print('NATIVE_UPDATE_CONTROL: PASS')
