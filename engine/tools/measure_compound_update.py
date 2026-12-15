"""Descriptive process-wall measurements in the same three CLI modes."""
import json, random, statistics, subprocess, sys, time
from pathlib import Path
out,rust,php=map(Path,sys.argv[1:4]);oracle='--oracle-only' in sys.argv[4:];work=out/'compound-update-bench';work.mkdir()
rng=random.Random(1002040);rows=[]
for n in (4096,16384,65536):
    for workload,body in [('array','$a=[19];$s+=++$a[0];'),('property_array','$o->v=["Z9"];$b=$o->v[0]++;$s+=($b==="Z9" && $o->v[0]==="AA0"?20:0);')]:
        src=f'<?php $s=0;$o=new stdClass();for($i=0;$i<{n};$i++){{{body}}}echo $s;'
        expected=n*20;p=work/f'{workload}-{n}.php';p.write_text(src)
        for rep in range(1,2 if oracle else 8):
            modes=['php'] if oracle else ['php','contiguous','segmented'];rng.shuffle(modes)
            for mode in modes:
                cmd=([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(rust)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
                t=time.perf_counter_ns();r=subprocess.run(cmd,capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                if r.returncode or r.stderr or r.stdout!=str(expected).encode():raise RuntimeError((workload,n,mode,r.returncode,r.stdout,r.stderr))
                rows.append(dict(case=workload,n=n,mode=mode,rep=rep,elapsed_ns=elapsed,checksum=expected))
                (out/'compound-update-bench.jsonl').write_text(''.join(json.dumps(row)+'\n' for row in rows))
        if oracle:print(f'ORACLE {workload} {n}: PASS');continue
        med={m:statistics.median(r['elapsed_ns'] for r in rows if r['n']==n and r['case']==workload and r['mode']==m)/1e6 for m in ('php','contiguous','segmented')}
        print(f'COMPOUND_UPDATE_BENCH {workload} N={n} '+' '.join(f'{m}={v:.6f} ms' for m,v in med.items())+' DESCRIPTIVE',flush=True)
assert len(rows)==(6 if oracle else 126)
print(f'COMPOUND_UPDATE_BENCH_MEASUREMENTS: {len(rows)}')
print('COMPOUND_UPDATE_BENCH_CAPTURE: PASS (descriptive only)')
