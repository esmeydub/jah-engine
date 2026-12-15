#!/usr/bin/env python3
"""PHP-source loop benchmarks. Same sources in PHP and both Rust array modes.
Wall time includes parsing/startup. New syntax unavailable in 0.61; not a speed gate.
"""
import json,random,statistics,subprocess,sys,time
from pathlib import Path
out,rust,php=map(Path,sys.argv[1:4]);oracle='--oracle-only' in sys.argv[4:];work=out/'element-flow-bench';work.mkdir();rng=random.Random(6207);rows=[]
workloads={
 'alias_increment':('$a=[10];$r=&$a[0];','$r++;','echo $a[0],":",$r;',lambda n:f'{n+10}:{n+10}'),
 'active_copy':('$a=[10,0];$r=&$a[0];','$b=$a;$b[0]=$i;unset($b);','echo $a[0],":",$r;',lambda n:f'{n-1}:{n-1}'),
 'single_copy':('$a=[10];$r=&$a[0];unset($r);$sum=0;','$b=$a;$b[0]=20;$sum+=$b[0];unset($b);','echo $a[0],":",$sum;',lambda n:f'10:{20*n}'),
 'bind_remove':('$a=[10];','$r=&$a[0];$r=20;unset($a[0],$r);$a[0]=10;','echo $a[0];',lambda n:'10'),
 'reverse_bind':('$a=[10];$r=0;','$a[0]=&$r;$r++;','echo $a[0],":",$r;',lambda n:f'{n}:{n}'),
}
for n in (4096,16384,65536):
    for name,(start,body,end,expected) in workloads.items():
        src=f'<?php {start}for($i=0;$i<{n};$i++){{{body}}}{end}'
        p=work/f'{name}-{n}.php';p.write_text(src)
        wanted=expected(n).encode()
        for rep in range(1,2 if oracle else 8):
            modes=['php'] if oracle else ['php','contiguous','segmented'];rng.shuffle(modes)
            for mode in modes:
                cmd=([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(rust)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
                t=time.perf_counter_ns();r=subprocess.run(cmd,capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                if r.returncode or r.stderr or r.stdout!=wanted:raise RuntimeError((name,n,mode,r.returncode,r.stdout,r.stderr,wanted))
                row=dict(case=name,n=n,mode=mode,rep=rep,elapsed_ns=elapsed,checksum=r.stdout.decode());rows.append(row)
                with (out/'element-flow-bench.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
        if oracle:print('ELEMENT_FLOW_BENCH_ORACLE',name,n,'PASS');continue
        samples={m:[r['elapsed_ns'] for r in rows if r['case']==name and r['n']==n and r['mode']==m] for m in ('php','contiguous','segmented')}
        med={m:statistics.median(v)/1e6 for m,v in samples.items()}
        spread={m:max(v)/min(v) for m,v in samples.items()}
        print('ELEMENT_FLOW_BENCH',json.dumps(dict(case=name,n=n,**med,repeatability=spread)),'DESCRIPTIVE',flush=True)
assert len(rows)==(15 if oracle else 315)
print('ELEMENT_FLOW_BENCH_MEASUREMENTS:',len(rows))
print('ELEMENT_FLOW_BENCH_CAPTURE: PASS (loops, process wall time; descriptive only)')
