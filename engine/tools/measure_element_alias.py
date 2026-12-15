#!/usr/bin/env python3
"""First real PHP-source element reference benchmarks; straight-line unrolled bodies.
No baseline 0.60: it cannot interpret these programs. Total process wall time,
including parsing/compilation, not isolated VM throughput or a speed gate.
"""
import json,random,statistics,subprocess,sys,time
from pathlib import Path
out,rust,php=map(Path,sys.argv[1:4]);oracle='--oracle-only' in sys.argv[4:];work=out/'element-alias-bench';work.mkdir();rng=random.Random(6107);rows=[]
setup='$a=[10,0];$k=0;$v=20;$r=&$a[$k];'
workloads={
 'active_copy':(setup,'$b=$a;$b[$k]=$v;unset($b);','echo $a[$k],":",$r;','20:20'),
 'single_copy':(setup+'unset($r);$sum=0;','$b=$a;$b[$k]=$v;$sum+=$b[$k];unset($b);','echo $a[$k],":",$sum;',None),
 'bind_remove':('$a=[10];$k=0;$v=20;$init=10;','$r=&$a[$k];$r=$v;unset($a[$k],$r);$a[$k]=$init;','echo $a[$k];','10'),
 'distant':('$a=['+','.join(['0']*257)+'];$k=256;$v=1;$r=&$a[0];','$b=$a;$b[$k]=$v;unset($b);','echo $a[0],":",$a[$k];','0:0'),
}
for n in (128,512):
    for name,(start,body,end,expected) in workloads.items():
        src='<?php '+start+body*n+end
        assert len(src)<65536
        p=work/f'{name}-{n}.php';p.write_text(src)
        wanted=(expected if expected is not None else f'10:{20*n}').encode()
        for rep in range(1,2 if oracle else 8):
            modes=['php'] if oracle else ['php','contiguous','segmented'];rng.shuffle(modes)
            for mode in modes:
                cmd=([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(rust)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
                t=time.perf_counter_ns();r=subprocess.run(cmd,capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                if r.returncode or r.stderr or r.stdout!=wanted:raise RuntimeError((name,n,mode,r.returncode,r.stdout,r.stderr,wanted))
                rows.append(dict(case=name,n=n,mode=mode,rep=rep,elapsed_ns=elapsed,checksum=r.stdout.decode()))
                (out/'element-alias-bench.jsonl').write_text(''.join(json.dumps(row)+'\n' for row in rows))
        if oracle:print('ELEMENT_ALIAS_BENCH_ORACLE',name,n,'PASS');continue
        med={m:statistics.median(r['elapsed_ns'] for r in rows if r['case']==name and r['n']==n and r['mode']==m)/1e6 for m in ('php','contiguous','segmented')}
        print('ELEMENT_ALIAS_BENCH',json.dumps(dict(case=name,n=n,**med)),'DESCRIPTIVE',flush=True)
assert len(rows)==(8 if oracle else 168)
print('ELEMENT_ALIAS_BENCH_MEASUREMENTS:',len(rows))
print('ELEMENT_ALIAS_BENCH_CAPTURE: PASS (unrolled source, process wall time)')
