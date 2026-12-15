#!/usr/bin/env python3
"""Same PHP source and exact output/return; bounded CFG flat scalar reference domain."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'element-flow';work.mkdir()
cases={'for_increment': ('$a=[10,20,30];$r=&$a[0];for($i=0;$i<100000;$i++){$r++;}echo $a[0];', '100010'), 'while_element': ('$a=[10];$r=&$a[0];$i=0;while($i<100){$a[0]+=2;$i++;}echo $r;', '210'), 'do_loop': ('$a=[10];$r=&$a[0];$i=0;do{$r++;$i++;}while($i<10);echo $a[0];', '20'), 'branch_binding': ('$a=[1,2];$i=0;if($i){$r=&$a[0];}else{$r=&$a[1];}$r=9;echo $a[0],":",$a[1];', '1:9'), 'branch_only': ('$a=[1];if(true){$r=&$a[0];}echo $a[0];', '1'), 'branch_merge_scalar_ref': ('$a=[1];$r=10;$i=1;if($i){$r=&$a[0];}$r+=3;echo $a[0],":",$r;', '4:4'), 'branch_merge_scalar_ref_other': ('$a=[1];$r=10;$i=0;if($i){$r=&$a[0];}$r+=3;echo $a[0],":",$r;', '1:13'), 'active_copy_loop': ('$a=[1,0];$r=&$a[0];for($i=0;$i<100;$i++){$b=$a;$b[0]=$i;unset($b);}echo $a[0],":",$r;', '99:99'), 'singleton_loop': ('$a=[1];$r=&$a[0];unset($r);$sum=0;for($i=0;$i<100;$i++){$b=$a;$b[0]=2;$sum+=$b[0];unset($b);}echo $a[0],":",$sum;', '1:200'), 'bind_unset_loop': ('$a=[1];for($i=0;$i<4100;$i++){$r=&$a[0];$r=2;unset($a[0],$r);$a[0]=1;}echo $a[0];', '1'), 'rebind_loop': ('$a=[1,2];$r=&$a[0];for($i=0;$i<10;$i++){$r=&$a[1];$r++;$r=&$a[0];$r+=2;}echo $a[0],":",$a[1],":",$r;', '21:12:21'), 'continue_break': ('$a=[0];$r=&$a[0];for($i=0;$i<10;$i++){if($i==2){continue;}if($i==5){break;}$r++;}echo $a[0];', '4'), 'nested_loops': ('$a=[0];$r=&$a[0];for($i=0;$i<3;$i++){for($j=0;$j<4;$j++){if($j==2){continue 2;}$r++;}}echo $a[0];', '6'), 'array_recreate': ('$a=[1];$r=&$a[0];for($i=0;$i<4;$i++){$a=[2];$r=&$a[0];$r++;}echo $a[0],":",$r;', '3:3'), 'short_circuit': ('$a=[1];$r=&$a[0];$x=false && ($r=9);$x=true || ($r=8);$x=($r>0?4:3);echo $a[0],":",$x;', '1:4'), 'switch_branch': ('$a=[1];$r=&$a[0];$i=2;switch($i){case 1:$r=5;break;case 2:$r=6;break;default:$r=7;}echo $a[0];', '6'), 'match_branch': ('$a=[1];$r=&$a[0];$i=2;$x=match($i){1=>($r=5),2=>($r=6),default=>($r=7)};echo $a[0],":",$x;', '6:6'), 'reverse_basic': ('$a=[1];$r=7;$a[0]=&$r;$a[0]=9;echo $r,":",$a[0];', '9:9'), 'reverse_existing_ref': ('$a=[1,2];$r=&$a[0];$a[1]=&$r;$a[1]=8;echo $a[0],":",$a[1],":",$r;', '8:8:8'), 'reverse_replacement': ('$a=[1];$r=&$a[0];$x=7;$a[0]=&$x;$x=9;echo $r,":",$a[0];', '1:9'), 'reverse_shared': ('$a=[1];$b=$a;$r=2;$b[0]=&$r;$r=3;echo $a[0],":",$b[0];', '1:3'), 'reverse_shared_active': ('$a=[1,2];$r=&$a[0];$b=$a;$b[1]=&$r;$r=3;echo $a[0],":",$a[1],":",$b[0],":",$b[1];', '3:2:3:3'), 'reverse_missing': ('$a=[];$a[4]=&$r;echo isset($r),":";$r=5;echo $a[4],":",count($a);', ':5:1'), 'reverse_loop': ('$a=[0];$r=1;for($i=0;$i<100;$i++){$a[0]=&$r;$a[0]++;}echo $r,":",$a[0];', '101:101'), 'reverse_same_cell': ('$a=[1];$r=&$a[0];$b=$a;$b[0]=&$r;unset($r);$b[0]=5;echo $a[0],":",$b[0];', '5:5'), 'reverse_single_collapse': ('$a=[1,2];$r=&$a[0];unset($r);$b=$a;$x=3;$b[1]=&$x;$r=&$a[0];$b[0]=9;echo $a[0],":",$b[0],":",$x;', '1:9:3'), 'gc_table_only': ('$a=[77];$r=&$a[0];unset($r);$b=[1];for($i=0;$i<4100;$i++){$r=&$b[0];unset($b[0],$r);$b[0]=1;}echo $a[0];', '77'), 'branch_destroy_table': ('$a=[1];$r=&$a[0];$b=$a;$b[1]=2;unset($r);$i=1;if($i){unset($b);}else{$b=[3];}$c=$a;$c[0]=5;echo $a[0],":",$c[0];', '1:5')}
cases['reverse_nested_exact_now_admitted']=('$a=[[1]];$r=2;$a[0][0]=&$r;','')
cases['foreach_exact_now_admitted']=('$a=[1];$r=&$a[0];foreach($a as $v){echo $v;}','1')
rows=[]
for name,(body,expected) in cases.items():
    p=work/(name+'.php');p.write_text('<?php '+body+'\n')
    a=subprocess.run([str(php),'-n','-d','error_reporting=-1',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=expected.encode() or a.stderr!=b'integer:1\n':raise RuntimeError((name,a.returncode,a.stdout,a.stderr,expected))
    if not oracle:
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex());rows.append(row)
            (out/'element-flow-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
            if b.returncode or b.stdout!=a.stdout or b.stderr!=a.stderr:raise RuntimeError(row)
    print('ELEMENT_FLOW_ORACLE' if oracle else 'ELEMENT_FLOW_DIFFERENTIAL',name,'PASS',flush=True)
negative={'join_array_or_ref': '$a=[1];$r=&$a[0];$i=1;if($i){$x=&$r;}else{$x=[2];}$x[0]=3;', 'join_undefined_read': '$a=[1];$i=0;if($i){$r=&$a[0];}echo $r;', 'backedge_array_or_scalar': '$a=[1];$r=&$a[0];for($i=0;$i<2;$i++){$a[0]=2;$a=3;}', 'backedge_reference_array_write': '$a=[1];$x=2;for($i=0;$i<2;$i++){$x=[3];$x=&$a[0];}', 'reverse_array': '$a=[1];$r=[2];$a[0]=&$r;', 'reverse_self': '$a=[1];$a[0]=&$a;', 'reverse_nested_depth_three': '$a=[[[1]]];$r=2;$a[0][0][0]=&$r;', 'reverse_append': '$a=[1];$r=2;$a[]=&$r;', 'reverse_rhs_element': '$a=[1,2];$a[0]=&$a[1];', 'unreachable_object': '$a=[1];$r=&$a[0];if(false){$o=new stdClass();}', 'foreach_structural': '$a=[1];$r=&$a[0];foreach($a as $v){unset($a[0]);}', 'uncalled_nested_return': 'function f(){return [[1]];}$a=[1];$r=&$a[0];'}
if not oracle:
    for name,body in negative.items():
        p=work/('reject-'+name+'.php');p.write_text('<?php '+body+'\n')
        for mode in ('contiguous','segmented'):
            b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())],capture_output=True,timeout=30)
            if b.returncode!=1 or b.stdout or b'compile error' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
    print('ELEMENT_FLOW_DIFFERENTIAL_EXECUTIONS:',len(rows))
    print('ELEMENT_FLOW_REJECTION_EXECUTIONS:',len(negative)*2)
    print('NATIVE_ELEMENT_FLOW: PASS (bounded CFG scalar domain)')
print('ELEMENT_FLOW_ORACLE_CASES:',len(cases))
