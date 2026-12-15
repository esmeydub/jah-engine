"""Explicit conversion amortization and typed slots; same-session A/B."""
import json, random, statistics, subprocess, sys
from pathlib import Path
out, exe = Path(sys.argv[1]), Path(sys.argv[2])
rng=random.Random(6022026)
jobs=[('prepare',n,c,('contiguous','prepared')) for n in (65536,262144) for c in (1,8,64)]
jobs += [('slots',n,0,('general','integer','widen')) for n in (65536,262144)]
rows=[]
def run(case,n,copies,mode):
    p=subprocess.run([str(exe),case,mode,str(n),str(copies)],check=True,capture_output=True,text=True,timeout=120)
    if p.stderr.strip(): raise RuntimeError(p.stderr)
    c,m,size,k,ns,checksum=p.stdout.strip().split(',')
    assert (c,m,int(size),int(k))==(case,mode,n,copies)
    assert int(ns)>0 and int(checksum)==(-copies if case=='prepare' else n*(n-1)//2)
    return dict(case=case,mode=mode,n=n,copies=copies,ns=int(ns),checksum=int(checksum))
for case,n,copies,modes in jobs:
    for mode in modes: run(case,n,copies,mode)
with (out/'organization-raw.jsonl').open('w') as f:
    for session in range(1,4):
        for rep in range(1,8):
            rng.shuffle(jobs)
            for case,n,copies,modes in jobs:
                order=list(modes); rng.shuffle(order)
                for mode in order:
                    r=dict(session=session,rep=rep,**run(case,n,copies,mode)); rows.append(r); f.write(json.dumps(r)+'\n')
        f.flush(); print(f'ORGANIZATION_SESSION {session}/3: PASS',flush=True)
assert len(rows)==378
summary=[]
for case,n,copies,modes in sorted(jobs):
    data={m:[r for r in rows if (r['case'],r['n'],r['copies'],r['mode'])==(case,n,copies,m)] for m in modes}
    assert all(len(v)==21 for v in data.values())
    med={m:statistics.median(r['ns'] for r in v) for m,v in data.items()}
    for mode in modes[1:]:
        ratios=[]
        for session in range(1,4):
            a,b=(statistics.median(r['ns'] for r in data[m] if r['session']==session) for m in (modes[0],mode))
            ratios.append(b/a)
        ratio=statistics.median(ratios)
        required=case=='prepare' and copies==64
        passed=ratio<=0.5 if required else None
        summary.append(dict(case=case,n=n,copies=copies,mode=mode,median_ns=med,session_ratios=ratios,ratio=ratio,passed=passed))
        print(f'{case:8} N={n:6} copies={copies:2} {modes[0]}={med[modes[0]]/1e6:.6f} ms {mode}={med[mode]/1e6:.6f} ms ratio={ratio:.4f} '+('PASS' if passed else 'FAIL' if required else 'DESCRIPTIVE'))
ok=all(r['passed'] is not False for r in summary)
(out/'organization-summary.json').write_text(json.dumps(dict(measurements=len(rows),results=summary,gate='PASS' if ok else 'REJECT'),indent=2)+'\n')
print('ORGANIZATION_MEASUREMENTS:',len(rows));print('PREPARATION_GATE:', 'PASS' if ok else 'REJECT')
sys.exit(0 if ok else 3)
