"""Wall-clock CLI timings with allocation churn, including startup. Descriptive only."""
import json, random, statistics, subprocess, sys, time
from pathlib import Path
out,rust,php=map(Path,sys.argv[1:4]); oracle='--oracle-only' in sys.argv[4:]
work=out/'gc-execution-bench';work.mkdir();rows=[];rng=random.Random(714)
for n in (4096,70000):
    for case in ('objects','cycles','aliases'):
        if case=='objects': body='$o=new stdClass();$o->x=$i;'
        elif case=='cycles': body='$a=new stdClass();$b=new stdClass();$a->next=$b;$b->next=$a;'
        else: body='$a=$i;$b=&$a;unset($a);unset($b);'
        p=work/f'{case}-{n}.php';p.write_text(f'<?php $i=0;while($i<{n}){{{body}$i=$i+1;}}echo $i;')
        for rep in range(1,2 if oracle else 8):
            modes=['php'] if oracle else ['php','contiguous','segmented'];rng.shuffle(modes)
            for mode in modes:
                cmd=([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(rust)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
                t=time.perf_counter_ns();r=subprocess.run(cmd,capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                if r.returncode or r.stderr or r.stdout!=str(n).encode():raise RuntimeError((case,n,mode,r.returncode,r.stdout,r.stderr))
                rows.append(dict(case=case,n=n,mode=mode,rep=rep,elapsed_ns=elapsed,checksum=n))
                (out/'gc-execution-bench.jsonl').write_text(''.join(json.dumps(row)+'\n' for row in rows))
        if oracle: print(f'ORACLE {case} {n}: PASS');continue
        med={m:statistics.median(r['elapsed_ns'] for r in rows if r['n']==n and r['case']==case and r['mode']==m)/1e6 for m in ('php','contiguous','segmented')}
        print(f'GC_EXECUTION_BENCH {case} N={n} '+' '.join(f'{m}={v:.6f} ms' for m,v in med.items())+' DESCRIPTIVE',flush=True)
assert len(rows)==(6 if oracle else 126)
print(f'GC_EXECUTION_BENCH_MEASUREMENTS: {len(rows)}')
