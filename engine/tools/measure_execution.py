"""VM register loop vs PHP source loop, descriptive only; validation and frame creation are timed in VM."""
import json, random, statistics, subprocess, sys
from pathlib import Path
out, exe, php, fixture = map(Path, sys.argv[1:5])
rng = random.Random(72026)
rows=[]
for n in (4096,65536,262144):
    for rep in range(1,8):
        modes=['rust','php']; rng.shuffle(modes)
        for mode in modes:
            cmd=[str(exe),'bench',str(n)] if mode=='rust' else [str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0',str(fixture),str(n)]
            p=subprocess.run(cmd, check=True, capture_output=True, text=True, timeout=60)
            if p.stderr.strip(): raise RuntimeError(p.stderr)
            size, ns, checksum=map(int,p.stdout.strip().split(','))
            if size!=n or ns<=0 or checksum!=n*(n-1)//2: raise RuntimeError('invalid sample')
            rows.append(dict(mode=mode,n=n,rep=rep,ns=ns,checksum=checksum))
            (out/'execution-raw.jsonl').write_text(''.join(json.dumps(r)+'\n' for r in rows))
assert len(rows)==42
summary=[]
for n in (4096,65536,262144):
    times={m:statistics.median(r['ns'] for r in rows if r['n']==n and r['mode']==m) for m in ('rust','php')}
    print(f'VM_LOOP N={n} rust={times["rust"]/1e6:.6f} ms php={times["php"]/1e6:.6f} ms DESCRIPTIVE')
    summary.append(dict(n=n,median_ns=times))
(out/'execution-summary.json').write_text(json.dumps(dict(measurements=len(rows),results=summary,scope='different execution paths, descriptive only'),indent=2)+'\n')
print('EXECUTION_MEASUREMENTS: 42')
print('EXECUTION_BENCHMARK_CAPTURE: PASS (descriptive only)')
