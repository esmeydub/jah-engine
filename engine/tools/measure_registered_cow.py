#!/usr/bin/env python3
"""Descriptive native storage-only timings, not PHP throughput or a regression gate."""
import json, statistics, subprocess, sys
from pathlib import Path
out,probe=map(Path,sys.argv[1:3]);rows=[];summaries=[]
for mode in ('contiguous','segmented'):
    for n in (4096,16384):
        pairs=[]
        for rep in range(7):
            pair={}
            for case in (('preserve','collapse') if rep%2==0 else ('collapse','preserve')):
                p=subprocess.run([str(probe),'bench',mode,case,str(n)],capture_output=True,timeout=60)
                if p.returncode or p.stderr or not p.stdout.strip().isdigit():raise RuntimeError((mode,n,case,p.returncode,p.stdout,p.stderr))
                t=int(p.stdout);assert t>0
                pair[case]=t;row=dict(mode=mode,n=n,rep=rep,case=case,elapsed_ns=t);rows.append(row)
                with (out/'registered-cow-bench.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
            pairs.append(pair)
        s=dict(mode=mode,n=n,preserve_ns=statistics.median(p['preserve'] for p in pairs),collapse_ns=statistics.median(p['collapse'] for p in pairs),paired_ratio=statistics.median(p['collapse']/p['preserve'] for p in pairs));summaries.append(s)
        print('REGISTERED_COW_NATIVE_BENCH',json.dumps(s),'DESCRIPTIVE',flush=True)
assert len(rows)==56
(out/'registered-cow-bench-summary.json').write_text(json.dumps(summaries,indent=2)+'\n')
print('REGISTERED_COW_NATIVE_MEASUREMENTS:',len(rows))
print('REGISTERED_COW_NATIVE_CAPTURE: PASS (explicit storage only)')
