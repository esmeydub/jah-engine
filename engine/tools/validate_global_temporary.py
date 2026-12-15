#!/usr/bin/env python3
"""Global temporary lifetime: differential existing source subset, no element aliases."""
import json,subprocess,sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'global-temporary';work.mkdir()
cases={'short_true': '$a=([1] ?: [2]);$a[0]=9;return $a[0]===9;',
 'short_false': '$a=([] ?: [2]);$a[0]=3;return $a[0]===3;',
 'short_nested': '$a=([[1]] ?: [[2]]);$a[0][0]=9;return $a[0][0]===9;',
 'coalesce': '$a=([1] ?? [2]);$a[0]=7;return $a[0]===7;',
 'bytes': '$s=(("a"."b") ?: "c");$s[0]="z";return $s==="zb";',
 'bytes_coalesce': '$s=((string)123 ?? "x");$s[0]="z";return $s==="z23";',
 'literal_true': '$x=true;$a=[$x?[1]:[2],3];$a[0][0]=7;return $a[0][0]===7 && '
                 '$a[1]===3;',
 'literal_false': '$x=false;$a=[$x?[1]:[2],3];$a[0][0]=7;return $a[0][0]===7 '
                  '&& $a[1]===3;',
 'mixed_literal': '$a=["x"=>false?[1]:[2],7=>3];return $a["x"][0]===2 && '
                  '$a[7]===3;',
 'match_hit': '$a=match([1]){[0]=>[3],[1]=>[4],default=>[5]};return $a[0]===4;',
 'match_default': '$a=match([9]){[0]=>[3],[1]=>[4],default=>[5]};return '
                  '$a[0]===5;',
 'match_multikey': '$a=match([2]){[1],[2]=>[3],default=>[4]};return $a[0]===3;',
 'match_early_default': '$a=match([2]){default=>[4],[1],[2]=>[3]};return '
                        '$a[0]===3;',
 'loop': '$s=0;for($i=0;$i<8;$i++){$a=([$i] ?: '
         '[99]);$a[0]+=1;$s+=$a[0];}return $s===36;',
 'continue': '$s=0;for($i=0;$i<5;$i++){$a=([$i] ?: '
             '[99]);if($i===2){continue;}$s+=$a[0];}return $s===8;',
 'loop_break': '$i=0;$s=0;while($i<7){$a=([$i] ?: '
               '[99]);$s+=$a[0];$i++;if($i===4){break;}}return $s===6;',
 'do_loop': '$i=0;$s=0;do{$a=[($i===0?1:2)];$s+=$a[0];$i++;}while($i<3);return '
            '$s===5;',
 'alias': '$a=[1];$r=&$a;$r=([2] ?: [3]);$b=$r;$b[0]=7;return $a[0]===2 && '
          '$b[0]===7;',
 'property': '$o=new '
             'stdClass();$o->a=[true?[1]:[2]];$b=$o->a;$o->a[0][0]=7;return '
             '$b[0][0]===1 && $o->a[0][0]===7;',
 'frame': 'function f($x){return '
          '[$x?[1]:[2]];}$a=f(true);$b=f(false);$a[0][0]=7;return $a[0][0]===7 '
          '&& $b[0][0]===2;',
 'call': 'function f($x){return $x+1;}$a=[true?f(2):f(4),6];return $a[0]===3 '
         '&& $a[1]===6;',
 'ref_call': 'function f(&$x){$x=([2] ?: [3]);return '
             '$x;}$a=[1];$b=f($a);$b[0]=9;return $a[0]===2 && $b[0]===9;',
 'object': '$o=new stdClass();$a=([$o] ?: '
           '[]);unset($o);$p=$a[0];$p->x=7;$q=$a[0];return $q->x===7;',
 'foreach': '$s=0;foreach([[1],[2]] as '
            '$v){$a=match($v){[1]=>[3],default=>[4]};$s+=$a[0];}return $s===7;',
 'nested_logic': '$a=[(true && false)?1:2,(false || true)?3:4];return '
                 '$a===[2,3];',
 'side_effect': '$i=0;$a=[true?++$i:++$i,++$i];return $a===[1,2] && $i===2;',
 'switch': '$s=0;switch(count([true?1:2])){case '
           '1:$s=3;break;default:$s=4;}return $s===3;',
 'comparison': 'return [true?1:2] === [false?2:1];'}
rows=[]
for name,body in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=b'boolean:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle:print('GLOBAL_TEMPORARY_ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
        rows.append(row);(out/'global-temporary-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('GLOBAL_TEMPORARY',name,'PASS (both modes)',flush=True)
print('GLOBAL_TEMPORARY_ORACLE_CASES:',len(cases))
if not oracle:
    print('GLOBAL_TEMPORARY_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('NATIVE_GLOBAL_TEMPORARY: PASS (bounded inter-block ownership subset)')
