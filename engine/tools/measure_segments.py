"""Compare the two representations in one executable; no external dependencies."""
import csv
import json
import random
import statistics as st
import subprocess
import sys
from pathlib import Path
out, exe = Path(sys.argv[1]), Path(sys.argv[2])
sizes = (4096,65536,262144)
cases = ('build','write','scan','exclusive','promote')
modes = ('contiguous','segmented')
rng = random.Random(20261202)
rows = []
def run(mode, case, n):
    p = subprocess.run([str(exe),'bench',mode,case,str(n)],capture_output=True,text=True,check=True,timeout=120)
    if p.stderr.strip(): raise RuntimeError(p.stderr)
    m,c,size,ns,check,shared = next(csv.reader(p.stdout.strip().splitlines()))
    assert (m,c,int(size)) == (mode,case,n) and int(ns)>0
    expected = {'build':n*(n-1)//2,'write':-64,'scan':4*n*(n-1),'exclusive':-4096,'promote':42}[case]
    assert int(check)==expected and int(shared)==(n//256-1 if mode=='segmented' else 0)
    return dict(mode=m,case=c,n=n,ns=int(ns),checksum=int(check),shared_blocks=int(shared))
jobs=[(c,n) for c in cases for n in sizes]
for c,n in jobs:
    for m in modes: run(m,c,n)
with (out/'segments-raw.jsonl').open('w') as f:
    for session in range(1,4):
        for rep in range(1,8):
            rng.shuffle(jobs)
            for c,n in jobs:
                order = list(modes); rng.shuffle(order)
                for m in order:
                    row=dict(session=session,rep=rep,**run(m,c,n)); rows.append(row); f.write(json.dumps(row)+'\n');f.flush()
        print(f'SEGMENT_SESSION {session}/3: PASS',flush=True)
assert len(rows)==630
summary=[]
for c in cases:
    for n in sizes:
        data={m:[r['ns'] for r in rows if r['mode']==m and r['case']==c and r['n']==n] for m in modes}
        assert all(len(x)==21 for x in data.values())
        ratios=[]
        for session in range(1,4):
            p50={m:st.median(r['ns'] for r in rows if r['mode']==m and r['case']==c and r['n']==n and r['session']==session) for m in modes}
            ratios.append(p50['segmented']/p50['contiguous'])
        ratio=st.median(ratios); med={m:st.median(v) for m,v in data.items()}
        required=c=='write' and n>=65536
        passed=ratio<=.5 if required else None
        summary.append(dict(case=c,n=n,median_ns=med,session_ratios=ratios,ratio=ratio,passed=passed))
        print(f'{c:10} N={n:6} contiguous={med["contiguous"]/1e6:.6f} segmented={med["segmented"]/1e6:.6f} ms ratio={ratio:.4f} {"PASS" if passed else "FAIL" if required else "DESCRIPTIVE"}')
ok=all(r['passed'] is not False for r in summary)
(out/'segments-summary.json').write_text(json.dumps(dict(measurements=len(rows),results=summary,gate='PASS' if ok else 'REJECT'),indent=2)+'\n')
print('SEGMENT_MEASUREMENTS:',len(rows));print('SEGMENT_WRITE_GATE:', 'PASS' if ok else 'REJECT')
sys.exit(0 if ok else 3)
