#!/usr/bin/env python3
"""Descriptive wall time for value-producing assignments; no new regression threshold."""
import json, random, statistics, subprocess, sys, time
from pathlib import Path
out,rust,php=map(Path,sys.argv[1:4]);oracle='--oracle-only' in sys.argv[4:];work=out/'assignment-expressions-bench';work.mkdir()
rng=random.Random(1002053);rows=[]
workloads={
 'variable':('$a=0;', '$r=($a+=1);if($r===$i+1){$sum+=1;}'),
 'array':('$a=[[0]];', '$r=($a[0][0]+=1);if($r===$i+1){$sum+=1;}'),
 'byte':('$s="abc";', '$r=($s[1]=7);if($r==="7"){$sum+=1;}'),
 'coalesce':('$a=[null];', '$r=($a[0]??=7);if($r===7){$sum+=1;}'),
}
for n in (4096,16384,65536):
    for name,(setup,body) in workloads.items():
        src=f'<?php $sum=0;{setup}for($i=0;$i<{n};$i++){{{body}}}echo $sum;'
        p=work/f'{name}-{n}.php';p.write_text(src)
        for rep in range(1,2 if oracle else 8):
            modes=['php'] if oracle else ['php','contiguous','segmented'];rng.shuffle(modes)
            for mode in modes:
                cmd=([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(rust)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
                t=time.perf_counter_ns();r=subprocess.run(cmd,capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                if r.returncode or r.stderr or r.stdout!=str(n).encode():raise RuntimeError((name,n,mode,r.returncode,r.stdout,r.stderr))
                rows.append(dict(case=name,n=n,mode=mode,rep=rep,elapsed_ns=elapsed,checksum=n))
                (out/'assignment-expressions-bench.jsonl').write_text(''.join(json.dumps(row)+'\n' for row in rows))
        if oracle:print(f'ORACLE {name} {n}: PASS');continue
        med={m:statistics.median(r['elapsed_ns'] for r in rows if r['n']==n and r['case']==name and r['mode']==m)/1e6 for m in ('php','contiguous','segmented')}
        print(f'ASSIGNMENT_EXPRESSIONS_BENCH {name} N={n} '+' '.join(f'{m}={v:.6f} ms' for m,v in med.items())+' DESCRIPTIVE',flush=True)
assert len(rows)==(12 if oracle else 252)
print(f'ASSIGNMENT_EXPRESSIONS_BENCH_MEASUREMENTS: {len(rows)}')
print('ASSIGNMENT_EXPRESSIONS_BENCH_CAPTURE: PASS (descriptive only)')
