#!/usr/bin/env python3
"""Native storage microbenchmark: raw handle vs explicit element ownership.
Not a Zend comparison; no PHP source executes on this path yet.
"""
import json
import statistics
import subprocess
import sys
from pathlib import Path

out, probe = map(Path, sys.argv[1:3])
rows, summaries = [], []
for mode in ('contiguous', 'segmented'):
    for case in ('share', 'split', 'rebind'):
        for n in (4096, 16384):
            pairs = []
            for rep in range(7):
                pair = {}
                order = ('raw', 'tracked') if rep % 2 == 0 else ('tracked', 'raw')
                for ownership in order:
                    r = subprocess.run([str(probe), mode, ownership, case, str(n)], capture_output=True, timeout=60)
                    if r.returncode or r.stderr or not r.stdout.strip().isdigit():
                        raise RuntimeError((mode, ownership, case, n, r.returncode, r.stdout, r.stderr))
                    elapsed = int(r.stdout.strip())
                    if elapsed <= 0:
                        raise RuntimeError('nonpositive timer')
                    pair[ownership] = elapsed
                    row = dict(mode=mode, case=case, n=n, rep=rep, ownership=ownership, elapsed_ns=elapsed)
                    rows.append(row)
                    with (out/'table-links-bench.jsonl').open('a') as f:
                        f.write(json.dumps(row)+'\n')
                pairs.append(pair)
            s = dict(mode=mode, case=case, n=n,
                     raw_ns=statistics.median(p['raw'] for p in pairs),
                     tracked_ns=statistics.median(p['tracked'] for p in pairs),
                     paired_ratio=statistics.median(p['tracked']/p['raw'] for p in pairs))
            summaries.append(s)
            print('TABLE_LINKS_NATIVE_BENCH',json.dumps(s),'DESCRIPTIVE',flush=True)
assert len(rows)==168
(out/'table-links-bench-summary.json').write_text(json.dumps(summaries,indent=2)+'\n')
print('TABLE_LINKS_NATIVE_MEASUREMENTS:',len(rows))
print('TABLE_LINKS_NATIVE_CAPTURE: PASS (storage only; not PHP semantics or throughput)')
