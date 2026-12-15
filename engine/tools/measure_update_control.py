"""Same PHP source, three CLI modes; wall-clock elapsed incl. startup/compile/exit. Descriptive only."""
import json, random, statistics, subprocess, sys, time
from pathlib import Path
out,rust,php=map(Path,sys.argv[1:4]);oracle='--oracle-only' in sys.argv[4:];work=out/'update-control-bench';work.mkdir()
rng=random.Random(1002027);rows=[]
for n in (4096,16384,65536):
    for workload in ('for_update','do_update'):
        prefix='<?php $s=0;$i=0;'
        if workload=='for_update':
            body=f'for($i=0;$i<{n};$i++){{$s+=$i;}}echo $s;'
        else:
            body=f'do{{$s+=$i;++$i;}}while($i<{n});echo $s;'
        expected=n*(n-1)//2
        p=work/f'{workload}-{n}.php';p.write_text(prefix+body)
        for rep in range(1,2 if oracle else 8):
            modes=['php'] if oracle else ['php','contiguous','segmented'];rng.shuffle(modes)
            for mode in modes:
                cmd=([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(rust)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
                t=time.perf_counter_ns();r=subprocess.run(cmd,capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                if r.returncode or r.stderr or r.stdout!=str(expected).encode():raise RuntimeError((workload,n,mode,r.returncode,r.stdout,r.stderr))
                rows.append(dict(case=workload,n=n,mode=mode,rep=rep,elapsed_ns=elapsed,checksum=expected))
                (out/'update-control-bench.jsonl').write_text(''.join(json.dumps(row)+'\n' for row in rows))
        if oracle: print(f'ORACLE {workload} {n}: PASS');continue
        med={m:statistics.median(r['elapsed_ns'] for r in rows if r['n']==n and r['case']==workload and r['mode']==m)/1e6 for m in ('php','contiguous','segmented')}
        print(f'UPDATE_CONTROL_BENCH {workload} N={n} '+ ' '.join(f'{m}={v:.6f} ms' for m,v in med.items())+' DESCRIPTIVE',flush=True)
assert len(rows)==(6 if oracle else 126)
print(f'UPDATE_CONTROL_BENCH_MEASUREMENTS: {len(rows)}')
print('UPDATE_CONTROL_BENCH_CAPTURE: PASS (descriptive only)')
