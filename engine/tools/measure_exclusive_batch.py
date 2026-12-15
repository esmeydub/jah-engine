"""Fixed exclusive-write batches; same-binary qualification, then paired version comparison."""
import hashlib
import json
import os
import statistics as st
import subprocess
import sys
from pathlib import Path

out, old, new = map(Path, sys.argv[1:4])
base, candidate = sys.argv[4:6]
assert base != candidate
allowed = sorted(os.sched_getaffinity(0))
cpu = next((c for c in allowed if c != 0), allowed[0])
os.sched_setaffinity(0, {cpu})
assert os.sched_getaffinity(0) == {cpu}
SIZES = (4096, 65536, 262144)
COUNT, WARM, SESSIONS, REPS = 65536, 4096, 6, 7
THRESHOLD = 1.15
hashes = {base: hashlib.sha256(old.read_bytes()).hexdigest(), candidate: hashlib.sha256(new.read_bytes()).hexdigest()}

def run_phase(name, paths, versions, symmetric):
    a, b = versions
    rows = []
    with (out / f'exclusive-{name}-raw.jsonl').open('x') as raw:
        for session in range(1, SESSIONS + 1):
            order = (a,b,b,a) if session % 2 else (b,a,a,b)
            for n in SIZES:
                for block, v in enumerate(order, 1):
                    proc = subprocess.run([str(paths[v]), str(n)], check=True, capture_output=True, text=True, timeout=120)
                    assert not proc.stderr.strip(), proc.stderr
                    lines = proc.stdout.splitlines()
                    assert len(lines) == REPS + 1
                    for expected, line in enumerate(lines):
                        size, r, ns, checksum, count, warm, warmcheck = map(int, line.split(','))
                        assert (size, r, count, warm) == (n, expected, COUNT, WARM)
                        assert ns > 0 and checksum == COUNT*(n-2) and warmcheck == WARM*(n-2)
                        row = dict(version=v, n=n, session=session, run=block, round=r, elapsed_ns=ns, ns_per_iteration=ns/COUNT, checksum=checksum, iterations=count, warmup_iterations=warm, warmup_checksum=warmcheck)
                        raw.write(json.dumps(row)+'\n')
                        raw.flush()
                        if r: rows.append(row)
            print(f'EXCLUSIVE_{name.upper()}_SESSION {session}/{SESSIONS}: CAPTURED', flush=True)
    assert len(rows) == 504
    results = []
    for n in SIZES:
        controls = {v: [] for v in versions}
        samples = {v: [] for v in versions}
        ratios = []
        for s in range(1, SESSIONS + 1):
            med = {}
            for v in versions:
                data = [r for r in rows if (r['n'],r['session'],r['version']) == (n,s,v)]
                blocks = sorted({r['run'] for r in data})
                assert len(data) == 14 and len(blocks) == 2
                block_medians = [st.median(r['ns_per_iteration'] for r in data if r['run'] == k) for k in blocks]
                controls[v].append(max(block_medians)/min(block_medians))
                vals = [r['ns_per_iteration'] for r in data]
                med[v] = st.median(vals)
                samples[v].extend(vals)
            ratios.append(med[b]/med[a])
        repeat = {v:st.median(c) for v,c in controls.items()}
        ratio = st.median(ratios)
        passed = all(x <= THRESHOLD for x in repeat.values()) and ratio <= THRESHOLD and (not symmetric or ratio >= 1/THRESHOLD)
        result = dict(probe='exclusive_batch_probe', case='exclusive', n=n, metric='ns_per_iteration', median_ns={v:st.median(vals) for v,vals in samples.items()}, session_ratios=ratios, median_ratio=ratio, threshold=THRESHOLD, repeatability_ratios=controls, repeatability_median=repeat, repeatability_passed=all(x <= THRESHOLD for x in repeat.values()), passed=passed)
        results.append(result)
        print(f'EXCLUSIVE_{name.upper()} N={n} ns/iteration={result["median_ns"]} ratio={ratio:.4f} repeatability={repeat} '+('PASS' if passed else 'REJECT'), flush=True)
    return dict(measurements=len(rows), warmup_observations=72, results=results, gate='PASS' if all(r['passed'] for r in results) else 'REJECT')

qualification = run_phase('qualification', {'A1':old,'A2':old}, ('A1','A2'), True)
comparison = None
if qualification['gate'] == 'PASS':
    comparison = run_phase('comparison', {base:old,candidate:new}, (base,candidate), False)
ok = qualification['gate'] == 'PASS' and comparison is not None and comparison['gate'] == 'PASS'
report = dict(protocol='EXCLUSIVE_FIXED_BATCH_V1', iterations=COUNT, internal_warmup_iterations=WARM, sessions=SESSIONS, reps_per_run=REPS, cpu=cpu, original_allowed=allowed, binary_hashes=hashes, qualification=qualification, comparison=comparison, gate='PASS' if ok else 'REJECT')
(out/'exclusive-batch-regression.json').write_text(json.dumps(report, indent=2)+'\n')
print('EXCLUSIVE_BATCH_GATE:', report['gate'], flush=True)
sys.exit(0 if ok else 3)
