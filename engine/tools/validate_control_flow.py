#!/usr/bin/env python3
"""Exact PHP stdout/typed return, plus explicit subset rejection contracts."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'control-flow';work.mkdir()
cases={'and_assign': '$a=true and false;return $a===true;',
 'or_assign': '$a=false or true;return $a===false;',
 'xor_assign': '$a=true xor true;return $a===true;',
 'and_parenthesized': '$a=(true and false);return $a===false;',
 'and_skip': '$a=0;false and ($a=3);return $a===0;',
 'or_skip': '$a=0;true OR ($a=3);return $a===0;',
 'or_rhs': '$a=0;false or $a=3;return $a===3;',
 'and_rhs': '$a=0;true AND $a=3;return $a===3;',
 'xor_eager': '$a=0;$r=(false xor ($a=3));return $r===true && $a===3;',
 'xor_live': '$a=false;$r=($a xor ($a=true));return $r===false && $a===true;',
 'xor_bool': 'return ((2 XOR "0")===true) && (([] xor null)===false);',
 'word_precedence': 'return (true or true xor true and false)===true && (false xor true and false)===false;',
 'symbol_precedence': '$a=false||true and false;return $a===true;',
 'word_chain': '$a=$b=false or $b=true;return $a===false && $b===true;',
 'word_array': '$a=[0];$a[0]=1 or ($a[0]=2);return $a===[1];',
 'word_property': '$o=new stdClass();$o->x=0 or $o->x=3;return $o->x===3;',
 'word_compound': '$a=2;$a+=3 and false;return $a===5;',
 'word_coalesce': '$a=null;$a??=4 and false;return $a===4;',
 'word_for': '$s=0;for($i=0 or false;$i<3;$i++ and true){$s+=$i;}return $s===3;',
 'word_call': 'function f(&$n){$n++;return true;}$n=0;f($n) or f($n);return $n===1;',
 'assign_tight': '$a=1;$b=0;$r=$a+$b=3;return $r===4 && $b===3;',
 'assign_logical_rhs': '$a=0;$r=true&&$a=4;return $a===4 && $r===true;',
 'assign_lazy_rhs': '$a=0;$r=false&&$a=4;return $a===0 && $r===false;',
 'assign_coalesce_rhs': '$a=null;$b=0;$r=$a??$b=3;return $r===3 && $b===3;',
 'assign_ternary_rhs': '$a=0;$r=false?1:$a=2;return $r===2 && $a===2;',
 'short_chain': '$a=0;$r=$a?:0?:3;return $r===3;',
 'short_lazy': '$a=0;$r=5?:($a=1)?:($a=2);return $r===5 && $a===0;',
 'short_parenthesized': 'return (false?:true)?true:false;',
 'full_middle': 'return (true?false?1:2:3)===2;',
 'concat_compare': 'return (1+2 . "x" === "3x")===true;',
 'switch_hit': '$x=0;switch(2){case 1:$x=1;break;case 2:$x=2;break;default:$x=3;}return $x===2;',
 'switch_fall': '$x=0;switch(1){case 1:$x+=1;case 2:$x+=2;default:$x+=4;}return $x===7;',
 'switch_default_mid_hit': '$x=0;switch(3){case 1:$x=1;break;default:$x=2;case 3:$x+=3;break;}return $x===3;',
 'switch_default_mid_miss': '$x=0;switch(4){case 1:$x=1;break;default:$x=2;case 3:$x+=3;break;}return '
                            '$x===5;',
 'switch_default_first': '$x=0;switch(2){default:$x=1;break;case 2:$x=2;break;}return $x===2;',
 'switch_default_only': '$x=0;switch(2){default:$x=1;}return $x===1;',
 'switch_no_hit': '$x=0;switch(2){case 1:$x=1;break;}return $x===0;',
 'switch_empty': '$a=0;switch(++$a){}return $a===1;',
 'switch_group': '$x=0;switch(1){case 1:case 2:$x=2;break;}return $x===2;',
 'switch_loose': '$x=0;switch("2"){case 2:$x=1;break;}return $x===1;',
 'switch_general': '$x=0;$a=[1];switch($a){case [1]:$x=1;break;}return $x===1;',
 'switch_live': '$a=1;$x=0;switch($a){case ($a=2):$x=1;break;case 1:$x=2;break;}return $a===2 && $x===1;',
 'switch_temp': '$a=1;$x=0;switch($a+0){case ($a=2):$x=1;break;case 1:$x=2;break;}return $a===2 && $x===2;',
 'switch_lazy_case': '$x=0;switch(1){case 1:$x=1;case 1/0:$x+=2;break;}return $x===3;',
 'switch_default_tests': '$a=0;$x=0;switch(3){default:$x=1;break;case ($a=2):$x=2;}return $a===2 && $x===1;',
 'switch_nested': '$x=0;switch(1){case 1:switch(2){case 2:$x=5;break;}$x+=1;break;}return $x===6;',
 'switch_break_two': '$x=0;for($i=0;$i<3;$i++){switch($i+0){case 1:break 2;default:$x++;}}return $x===1 && '
                     '$i===1;',
 'switch_continue_two': '$x=0;for($i=0;$i<3;$i++){switch($i+0){case 1:continue '
                        '2;default:$x++;}$x+=10;}return $x===22;',
 'switch_foreach_break': '$x=0;switch(1+0){case 1:foreach([1,2] as $v){$x+=$v;break 2;}$x=99;}return $x===1;',
 'switch_foreach_continue': '$x=0;foreach([1,2,3] as $v){switch($v+0){case 2:continue '
                            '2;default:$x+=$v;}}return $x===4;',
 'switch_return': 'function f($x){switch($x){case 2:return 7;default:return 8;}}return f(2)===7 && f(3)===8;'}
negative={'full_chain': ('return true?1:2?3:4;', 'compile error'),
 'mixed_chain1': ('return true?1:2?:4;', 'compile error'),
 'mixed_chain2': ('return true?:2?3:4;', 'compile error'),
 'duplicate_default': ('switch(1){default:break;default:break;}', 'compile error'),
 'continue_switch': ('switch(1){case 1:continue;}', 'compile error'),
 'continue_outer_switch': ('switch(1){case 1:while(true){continue 2;}}', 'compile error'),
 'bad_label': ('switch(1){echo 1;}', 'compile error'),
 'bad_case': ('switch(1){case :break;}', 'compile error'),
 'bad_level': ('switch(1){case 1:break 2;}', 'compile error'),
 'unterminated': ('switch(1){case 1:break;', 'compile error'),
 'alternative_syntax': ('switch(1):case 1:break;endswitch;', 'compile error'),
 'word_missing_rhs': ('return true and;', 'compile error')}
for name,body in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body)
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=b'boolean:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode or b.stdout or b.stderr!=a.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        with (out/'control-flow-differential.jsonl').open('a') as f:f.write(json.dumps(dict(case=name,mode=mode,php_return=a.stderr.hex(),rust_return=b.stderr.hex()))+'\n')
print('CONTROL_FLOW_ORACLE_CASES:',len(cases))
if oracle:sys.exit(0)
for name,(body,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
print('CONTROL_FLOW_DIFFERENTIAL_EXECUTIONS:',2*len(cases))
print('CONTROL_FLOW_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_CONTROL_FLOW: PASS')
