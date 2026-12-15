"""Native flat array source parity in both representations, including typed ordered return."""
import json, random, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5])
work=out/'array-source-cases';work.mkdir()
cases={
'cow':b"<?php $a=[10,20];$b=$a;$b[0]=99;$b[]=30;echo $a[0],':',$b[0],':',count($a),':',count($b);return $b;",
'keys':b"<?php $a=[-4=>1,2,'01'=>3,'1'=>4,true=>5,null=>6,'\x00\xff'=>7,];$a[]=8;return $a;",
'negative':b"<?php $a=[-4=>1,2];$a[]=3;return $a;",
'key_strings':b"<?php $a=['0'=>1,'-0'=>2,'01'=>3,'+1'=>4,'-4'=>5,'9223372036854775808'=>6];$a['1']=7;$a[]=8;return $a;",
'bool':b"<?php $a=[];if($a){echo 'bad';}else{echo 'empty';}$a[]=null;if($a){echo ':full';}return count($a);",
'fresh':b"<?php $i=0;$s=0;while($i<4){$a=[1];$a[0]=$a[0]+$i;$s=$s+$a[0];$i=$i+1;}return $s;",
'blocks':b"<?php $a=[];$i=0;while($i<600){$a[]=$i;$i=$i+1;}$b=$a;$b[255]=-1;$b[256]=-2;$b[599]=-3;echo $a[255],':',$a[256],':',$a[599];return $b;",
'binary':b"<?php $a=['\x00\xff'=>'\x80\x00', 'x'=>false, 1=>-0.0, 2=>null];$b=$a;$b['\x00\xff']='new';echo $a['\x00\xff'];return $b;",
'promotion':b"<?php $a=[1,2,3];$b=$a;$b['x']=4;$b[8]=5;$b[]=6;echo count($a);return $b;",
'overwrite':b"<?php $a=[1,2];$k=1;$a[$k]=$a[0]+4;echo $a[$k];return $a;",
'literal_read':b"<?php return [1,2,3][1];",
'empty':b"<?php return [];",
'long-nested':b"<?php $a=ArRaY(3=>array(5),'a'=>[],9,);$b=$a;$b[3][0]=8;$b[]=11;echo $a[3][0],':',$b[3][0];return $b;",
'long-evaluation-order':b"<?php function mark($n){echo $n;return $n;}array(mark(1)=>mark(2),mark(3));return array(mark(4)=>mark(5),mark(6));",
'long-immediate-read':b"<?php return array(array(9),array())[0][0];",
}
rng=random.Random(902026)
for i in range(12):
    n=rng.randrange(10,650); k=rng.randrange(n);v=rng.randrange(-1000,1000)
    cases[f'generated-{i:02}']=f'<?php $a=[];$i=0;while($i<{n}){{$a[]=$i;$i=$i+1;}}$b=$a;$b[{k}]={v};$b[]=7;echo $a[{k}],\':\',$b[{k}];return $b;'.encode()
assert len(cases)==27
records=[]
for name,src in cases.items():
    p=work/(name+'.php');p.write_bytes(src)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(p.resolve())],capture_output=True,timeout=30)
    if a.returncode: raise RuntimeError((name,a.stderr))
    for mode in ('contiguous','segmented'):
        cmd=[str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())]
        b=subprocess.run(cmd,capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex(),php_return=a.stderr.hex(),rust_return=b.stderr.hex())
        records.append(row);(out/'array-source-differential.json').write_text(json.dumps(records,indent=2)+'\n')
        if b.returncode or a.stdout!=b.stdout or a.stderr!=b.stderr: raise RuntimeError((name,mode,row))
    print(f'ARRAY_SOURCE {name}: PASS (both modes)',flush=True)
negative={'missing':(b'<?php $a=[];return $a[0];',b'MissingArrayKey'),'float_key':(b'<?php $a=[];$a[1.5]=1;',b'InvalidArrayKey'),'scalar_intermediate':(b'<?php $a=[1];$a[0][1]=2;',b'UnsupportedOperands'),'intermediate_append':(b'<?php $a=[];$a[][1]=2;',b'compile error'),'syntax':(b'<?php $a=[1,,2];',b'compile error'),'scalar':(b'<?php $a=1;$a[]=2;',b'UnsupportedOperands'),'undefined':(b'<?php return $a[0];',b'UndefinedSlot'),'array_limit':(b'<?php $a=[];$i=0;while($i<262145){$a[]=$i;$i=$i+1;}return count($a);',b'LimitExceeded')}
for name,(src,marker) in negative.items():
    p=work/('reject-'+name+'.php');p.write_bytes(src)
    for mode in ('contiguous','segmented'):
        cmd=[str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(p.resolve())]
        b=subprocess.run(cmd,capture_output=True,timeout=60)
        (work/f'reject-{name}-{mode}.stderr').write_bytes(b.stderr)
        if b.returncode!=1 or b.stdout or marker not in b.stderr: raise RuntimeError((name,mode,b.returncode,b.stderr))
    print(f'ARRAY_REJECTION {name}: PASS (both modes)',flush=True)
print('ARRAY_SOURCE_FILES: 27')
print('ARRAY_DIFFERENTIAL_EXECUTIONS: 54')
print('ARRAY_REJECTION_EXECUTIONS: 16')
print('NATIVE_ARRAY_SOURCE: PASS')
