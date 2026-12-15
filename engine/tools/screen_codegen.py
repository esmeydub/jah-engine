"""Choose one build profile using separate screening sessions. No publication gate here."""
import csv
import json
import random
import statistics as st
import subprocess
import sys
from pathlib import Path

out = Path(sys.argv[1])
base = Path(sys.argv[2])
root = Path(sys.argv[3])
variants = {'baseline': base, **{p: root / p / 'release' for p in ('default','thin','fat')}}
probes = {'phase04_probe': ('bytes_growth','bytes_reserved','slots_growth','slots_reserved'),
          'phase05_probe': ('read','write','exclusive')}
sizes = (4096,65536,262144)
rng = random.Random(842732)
medians = {}
count = 0
for session in range(1,4):
    for probe, cases in probes.items():
        order = list(variants)
        rng.shuffle(order)
        for variant in order:
            proc = subprocess.run([str(variants[variant]/probe),'bench'],capture_output=True,text=True,check=True,timeout=180)
            if proc.stderr.strip(): raise RuntimeError(proc.stderr)
            (out/f'screen-{session}-{variant}-{probe}.csv').write_text(proc.stdout)
            lines = proc.stdout.splitlines()
            assert 'LAYOUT Value size=16 align=8' in lines
            rows = list(csv.DictReader(x for x in lines if not x.startswith('LAYOUT ')))
            assert len(rows)==len(cases)*len(sizes)*7
            count += len(rows)
            for case in cases:
                for n in sizes:
                    group = [r for r in rows if r['case']==case and int(r['n'])==n]
                    assert sorted(int(r['round']) for r in group)==list(range(1,8))
                    if probe=='phase04_probe':
                        expected=n*sum(b'0123456789abcdef') if case.startswith('bytes') else n*(n-1)//2
                    else:
                        expected=64*(n-(1 if case=='read' else 2))
                    assert all(int(r['checksum'])==expected and int(r['elapsed_ns'])>0 for r in group)
                    medians[session,variant,case,n]=st.median(int(r['elapsed_ns']) for r in group)
    print(f'SCREEN_SESSION {session}/3: PASS',flush=True)
summary={}
for variant in ('default','thin','fat'):
    metrics=[]
    for case in (*probes['phase04_probe'],'write'):
        for n in sizes[1:]:
            ratios=[medians[s,variant,case,n]/medians[s,'baseline',case,n] for s in range(1,4)]
            ratio=st.median(ratios)
            threshold=.90 if case.startswith('slots') else 1.15
            metrics.append(dict(case=case,n=n,ratio=ratio,threshold=threshold,session_ratios=ratios))
            print(f'{variant:7} {case:15} N={n:6} ratio={ratio:.4f} screen={"PASS" if ratio<=threshold else "FAIL"}')
    worst=max(m['ratio']/m['threshold'] for m in metrics)
    summary[variant]=dict(metrics=metrics,worst_normalized_ratio=worst)
# Predeclared selection: minimize worst ratio relative to its gate, then prefer simpler profile on exact tie.
chosen=min(('default','thin','fat'),key=lambda v:summary[v]['worst_normalized_ratio'])
assert count==1764
(out/'screen-summary.json').write_text(json.dumps(dict(measurements=count,selected=chosen,profiles=summary),indent=2)+'\n')
(out/'selected-profile.txt').write_text(chosen+'\n')
print('SCREEN_MEASUREMENTS:',count)
print('SELECTED_PROFILE:',chosen)
print('SCREEN_NOT_A_PUBLICATION_GATE')
