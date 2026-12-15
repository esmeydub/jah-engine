#!/usr/bin/env python3
"""Exact PHP stdout/typed return, plus explicit subset rejection contracts."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'assignment-expressions';work.mkdir()
cases={'chain': '$a=$b=10;return $a===10 && $b===10;',
 'right_assoc': '$a=0;$b=1;$c=2;$r=($a=$b+($c=4));return $a===5 && $b===1 && '
                '$c===4 && $r===5;',
 'variable_compound': '$a=10;$r=($a+=5);$a=99;return $r===15 && $a===99;',
 'number_route': '$a=2;$r=($a**=3);return $r===8 && $a===8;',
 'general_route': '$a=2;$r=($a**=3);$unused=[];return $r===8 && $a===8;',
 'alias': '$a=1;$r=&$a;$v=($r+=3);$r=5;return $v===4 && $a===5;',
 'snapshot': '$a=0;$v=($a=2)+($a=3);return $v===5 && $a===3;',
 'live_cv': '$a=1;$v=$a+($a=2);return $v===4 && $a===2;',
 'array_cow': '$a=[1];$b=$a;$r=($b[0]=[2]);$b[0][0]=3;return $a===[1] && '
              '$r===[2] && $b===[[3]];',
 'array_append': '$a=[];$r=($a[]=7);return $r===7 && $a===[7];',
 'nested_append': '$a=[];$r=($a[0][]=7);return $r===7 && $a===[[7]];',
 'property_append': '$o=new stdClass();$o->a=[];$r=($o->a[]=7);return $r===7 '
                    '&& $o->a===[7];',
 'property_alias': '$o=new stdClass();$a=1;$o->v=&$a;$r=($o->v=8);$a=9;return '
                   '$r===8 && $o->v===9;',
 'object_result': '$a=new stdClass();$b=($a->x=new stdClass());$b->v=3;return '
                  '$a->x===$b && $b->v===3;',
 'byte_int': '$s="abc";$r=($s[1]=7);return $r==="7" && $s==="a7c";',
 'byte_true': '$s="abc";$r=($s[-1]=true);return $r==="1" && $s==="ab1";',
 'byte_growth': '$s="a";$r=($s[3]="x");return $r==="x" && $s==="a  x";',
 'byte_binary': '$s="ab";$r=($s[0]="\\x00");return $r==="\\x00" && '
                '$s==="\\x00b";',
 'byte_cow': '$s="abc";$b=$s;$r=($b[1]="z");return $s==="abc" && $r==="z" && '
             '$b==="azc";',
 'byte_nested': '$a=[["ab"]];$b=$a;$r=($b[0][0][-1]=9);return $r==="9" && '
                '$a===[["ab"]] && $b===[["a9"]];',
 'byte_property': '$o=new stdClass();$o->a=["ab"];$r=($o->a[0][1]=7);return '
                  '$r==="7" && $o->a[0]==="a7";',
 'byte_property_alias': '$o=new '
                        'stdClass();$s="ab";$o->s=&$s;$r=($o->s[0]=7);return '
                        '$r==="7" && $s==="7b";',
 'coalesce_undefined': '$r=($a??=8);return $r===8 && $a===8;',
 'coalesce_false': '$a=false;$r=($a??=1/0);return $r===false && $a===false;',
 'coalesce_array': '$a=[];$r=($a[0][1]??=4);return $r===4 && $a[0][1]===4;',
 'coalesce_property': '$o=new '
                      'stdClass();$r=($o->a??=4);$v=($o->a??=1/0);return '
                      '$r===4 && $v===4;',
 'coalesce_string_hit': '$s="ab";$r=($s[-1]??=1/0);return $r==="b" && '
                        '$s==="ab";',
 'coalesce_alias': '$a=null;$b=&$a;$r=($b??=8);return $r===8 && $a===8;',
 'compound_path': '$a=[[2]];$r=($a[0][0]*=3);return $r===6 && $a[0][0]===6;',
 'compound_property': '$o=new stdClass();$o->v=8;$r=($o->v>>=1);return $r===4 '
                      '&& $o->v===4;',
 'compound_property_path': '$o=new '
                           'stdClass();$o->a=[2];$r=($o->a[0]**=3);return '
                           '$r===8 && $o->a[0]===8;',
 'compound_statement': '$a=[2];$a[0]*=3;$a[0]-=1;$a[0]<<=1;return $a[0]===10;',
 'compound_property_statement': '$o=new stdClass();$o->x=2;$o->x+=3;return '
                                '$o->x===5;',
 'compound_cow': '$a=[[2]];$b=$a;$r=($b[0][0]+=3);return $r===5 && '
                 '$a[0][0]===2 && $b[0][0]===5;',
 'compound_concat': '$a=["a"];$r=($a[0].="b");return $r==="ab" && '
                    '$a[0]==="ab";',
 'computed_key_once': 'function k(&$n){$n++;return '
                      '0;}$n=0;$a=[2];$r=($a[k($n)]*=3);return $n===1 && '
                      '$r===6 && $a[0]===6;',
 'key_live': '$a=[1,2];$i=0;$r=($a[$i]+=($i=1));return $r===3 && $a===[1,3];',
 'coalesce_key_live': 'function f(&$k){$k=1;return '
                      '9;}$k=0;$a=[];$r=($a[$k]??=f($k));return $r===9 && '
                      '$a[1]===9;',
 'branch': '$a=0;$r=true?($a=4):($a=8);return $r===4 && $a===4;',
 'short_circuit': '$a=0;$r=false&&($a=8);$v=true||($a=9);return $a===0 && '
                  '$r===false && $v===true;',
 'argument': 'function f($x,$y){return '
             '$x*10+$y;}$a=0;$r=f(($a=2),($a=3));return $r===23 && $a===3;',
 'condition': '$a=0;if($a=3){$a+=1;}return $a===4;',
 'array_literal': '$a=0;$r=[($a=2),($a=3)];return $r===[2,3] && $a===3;',
 'array_union': '$a=[[0=>1]];$r=($a[0]+=[0=>9,1=>2]);return $r===[1,2] && '
                '$a===[[1,2]];',
 'add_array': '$a=[8];$r=($a[0]+=3);return $r===11 && $a[0]===11;',
 'add_object': '$o=new stdClass();$o->x=8;$r=($o->x+=3);return $r===11 && '
               '$o->x===11;',
 'sub_array': '$a=[8];$r=($a[0]-=3);return $r===5 && $a[0]===5;',
 'sub_object': '$o=new stdClass();$o->x=8;$r=($o->x-=3);return $r===5 && '
               '$o->x===5;',
 'mul_array': '$a=[8];$r=($a[0]*=3);return $r===24 && $a[0]===24;',
 'mul_object': '$o=new stdClass();$o->x=8;$r=($o->x*=3);return $r===24 && '
               '$o->x===24;',
 'div_array': '$a=[8];$r=($a[0]/=2);return $r===4 && $a[0]===4;',
 'div_object': '$o=new stdClass();$o->x=8;$r=($o->x/=2);return $r===4 && '
               '$o->x===4;',
 'mod_array': '$a=[8];$r=($a[0]%=3);return $r===2 && $a[0]===2;',
 'mod_object': '$o=new stdClass();$o->x=8;$r=($o->x%=3);return $r===2 && '
               '$o->x===2;',
 'pow_array': '$a=[8];$r=($a[0]**=2);return $r===64 && $a[0]===64;',
 'pow_object': '$o=new stdClass();$o->x=8;$r=($o->x**=2);return $r===64 && '
               '$o->x===64;',
 'and_array': '$a=[8];$r=($a[0]&=3);return $r===0 && $a[0]===0;',
 'and_object': '$o=new stdClass();$o->x=8;$r=($o->x&=3);return $r===0 && '
               '$o->x===0;',
 'or_array': '$a=[8];$r=($a[0]|=3);return $r===11 && $a[0]===11;',
 'or_object': '$o=new stdClass();$o->x=8;$r=($o->x|=3);return $r===11 && '
              '$o->x===11;',
 'xor_array': '$a=[8];$r=($a[0]^=3);return $r===11 && $a[0]===11;',
 'xor_object': '$o=new stdClass();$o->x=8;$r=($o->x^=3);return $r===11 && '
               '$o->x===11;',
 'shl_array': '$a=[8];$r=($a[0]<<=1);return $r===16 && $a[0]===16;',
 'shl_object': '$o=new stdClass();$o->x=8;$r=($o->x<<=1);return $r===16 && '
               '$o->x===16;',
 'shr_array': '$a=[8];$r=($a[0]>>=1);return $r===4 && $a[0]===4;',
 'shr_object': '$o=new stdClass();$o->x=8;$r=($o->x>>=1);return $r===4 && '
               '$o->x===4;',
 'concat_array': '$a=[8];$r=($a[0].="x");return $r==="8x" && $a[0]==="8x";',
 'concat_object': '$o=new stdClass();$o->x=8;$r=($o->x.="x");return $r==="8x" '
                  '&& $o->x==="8x";'}
negative={'compound_byte': ('$s="12";return ($s[0]+=1);', 'UnsupportedOperands'),
 'compound_byte_concat': ('$s="ab";return ($s[0].="x");',
                          'UnsupportedOperands'),
 'compound_byte_statement': ('$s="12";$s[0]+=1;', 'UnsupportedOperands'),
 'coalesce_byte_miss': ('$s="ab";return ($s[3]??="x");', 'UnsupportedOperands'),
 'byte_multi': ('$s="ab";return ($s[0]="xy");', 'UnsupportedOperands'),
 'byte_bound': ('$s="ab";return ($s[1048576]="x");', 'ResourceLimit'),
 'append_compound': ('$a=[];return ($a[]+=1);', 'compile error'),
 'append_coalesce': ('$a=[];return ($a[]??=1);', 'compile error'),
 'reference_expression': ('$a=1;return ($b=&$a);', 'compile error'),
 'missing_rhs': ('return ($a=);', 'compile error'),
 'bad_destination': ('return (1=2);', 'compile error'),
 'missing_compound_key': ('$a=[];return ($a[0]+=1);', 'MissingArrayKey')}
for name,body in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body)
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout or a.stderr!=b'boolean:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr))
    if oracle:continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        if b.returncode or b.stdout or b.stderr!=a.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        with (out/'assignment-expressions-differential.jsonl').open('a') as f:f.write(json.dumps(dict(case=name,mode=mode,php_return=a.stderr.hex(),rust_return=b.stderr.hex()))+'\n')
print('ASSIGNMENT_EXPRESSIONS_ORACLE_CASES:',len(cases))
if oracle:sys.exit(0)
for name,(body,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_text('<?php '+body)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker.encode() not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
print('ASSIGNMENT_EXPRESSIONS_DIFFERENTIAL_EXECUTIONS:',2*len(cases))
print('ASSIGNMENT_EXPRESSIONS_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_ASSIGNMENT_EXPRESSIONS: PASS')
