#!/usr/bin/env python3
"""Local temporary lifetime: differential existing source subset, no element aliases."""
import json,subprocess,sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'temporary-lifetime';work.mkdir()
cases={
'literal':'$a=[1,2];$a[0]=9;return $a[0]===9 && $a[1]===2;',
'nested':'$a=[[1],[2]];$a[0][0]=9;return $a[0][0]===9 && $a[1][0]===2;',
'mixed':'$a=["x"=>[1],5=>[2]];$a["x"][0]=9;return $a["x"][0]===9 && $a[5][0]===2;',
'copy':'$a=[1];$b=$a;$b[0]=9;return $a[0]===1 && $b[0]===9;',
'alias':'$a=[1];$r=&$a;$r=[2,3];$b=$r;$r[0]=8;return $a[0]===8 && $b[0]===2;',
'concat':'$s="a"."b";$s[0]="z";return $s==="zb";',
'cast':'$s=(string)123;$s[1]="x";return $s==="1x3";',
'bytes_copy':'$s="a"."b";$t=$s;$s[0]="x";return $s==="xb" && $t==="ab";',
'bytes_alias':'$s="a";$r=&$s;$r="b"."c";$r[0]="x";return $s==="xc";',
'branch':'$a=[];$b=$a ?: [4];return count($a)===0 && $b[0]===4;',
'short':'$a=([1] ?: [2]);return $a[0]===1;',
'full_ternary':'$a=true?[1]:[2];$b=false?[3]:[4];return $a[0]===1 && $b[0]===4;',
'coalesce':'$a=null;$b=$a??[5];return $a===null && $b[0]===5;',
'condition':'$x=0;if(false){$x=count([[1]]);}else{$x=count([[2],[3]]);}return $x===2;',
'loop':'$i=0;$n=0;while($i<5){$i++;$a=[[$i]];if($i===2){continue;}$n+=$a[0][0];if($i===4){break;}}return $n===8;',
'foreach':'$s=0;foreach([[1],[2],[3]] as $a){$s+=$a[0];$a[0]=9;}return $s===6;',
'foreach_break':'$s=0;foreach([[1],[2]] as $a){$s+=$a[0];break;}return $s===1;',
'call':'function f(&$x){$x=[[2]];return $x;}$a=[1];$b=f($a);$b[0][0]=7;return $a[0][0]===2 && $b[0][0]===7;',
'by_value':'function f($a){$a[0][0]=9;return $a;}$a=[[1]];$b=f($a);return $a[0][0]===1 && $b[0][0]===9;',
'inline_argument':'function f($a){return count($a);}return f([[1],[2]])===2;',
'property':'$o=new stdClass();$o->a=[[1]];$b=$o->a;$o->a[0][0]=8;return $b[0][0]===1 && $o->a[0][0]===8;',
'property_alias':'$o=new stdClass();$o->a=[1];$r=&$o->a;$r=[2];return $o->a[0]===2;',
'identity':'$o=new stdClass();$a=[$o];$p=$a[0];$p->x=1;return $o->x===1;',
'match':'$a=match([1]){[1]=>[2],default=>[3]};return $a[0]===2;',
'switch':'$x=0;switch(count([[1]])){case 1:$x=count([1,2]);break;default:$x=9;}return $x===2;',
'array_compare':'return [[1],[2]]===[[1],[2]];',
'union':'$a=[1]+[1=>2];return $a===[1,2];',
}
rows=[]
for name,body in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=b'boolean:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle:print('TEMPORARY_LIFETIME_ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
        rows.append(row);(out/'temporary-lifetime-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('TEMPORARY_LIFETIME',name,'PASS (both modes)',flush=True)
print('TEMPORARY_LIFETIME_ORACLE_CASES:',len(cases))
if not oracle:
    print('TEMPORARY_LIFETIME_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('NATIVE_TEMPORARY_LIFETIME: PASS (local ownership subset)')
