"""Same-session regression capture, no speed gates. All raw measurements retained."""
import csv
import json
import statistics as st
import subprocess
import sys
from pathlib import Path

out = Path(sys.argv[1])
versions = {'0.1.0': Path(sys.argv[2]), '0.2.0': Path(sys.argv[3]), '0.3.0': Path(sys.argv[4])}
sizes = (4096,65536,262144)
cases = ('bytes_growth','bytes_reserved','slots_growth','slots_reserved')
records = []
layouts = {}
for session in range(3):
    order = list(versions)
    order = order[session:] + order[:session]
    for version in order:
        binary = versions[version] / 'phase04_probe'
        data = subprocess.check_output([binary,'bench'],text=True,timeout=180)
        (out/f'paired-{version}-{session+1}.csv').write_text(data)
        lines = data.splitlines()
        layout = [x for x in lines if x.startswith('LAYOUT ')]
        assert len(layout)==3
        if version in layouts: assert layouts[version]==layout
        layouts[version]=layout
        rows=list(csv.DictReader(x for x in lines if not x.startswith('LAYOUT ')))
        assert len(rows)==84
        for case in cases:
            for n in sizes:
                g=[r for r in rows if r['case']==case and int(r['n'])==n]
                assert sorted(int(r['round']) for r in g)==list(range(1,8))
                check=n*sum(b'0123456789abcdef') if case.startswith('bytes') else n*(n-1)//2
                assert all(int(r['checksum'])==check and int(r['elapsed_ns'])>0 for r in g)
                records.extend(dict(version=version,session=session+1,**r) for r in g)
    print(f'PAIRED_SESSION {session+1}/3: PASS',flush=True)
print('=== SAME-SESSION F04 REGRESSION ===')
summary=[]
for version,layout in layouts.items():
    for line in layout: print(version,line)
for case in cases:
    for n in sizes:
        times={v: [int(r['elapsed_ns']) for r in records if r['version']==v and r['case']==case and int(r['n'])==n] for v in versions}
        assert all(len(x)==21 for x in times.values())
        med={v: st.median(x) for v,x in times.items()}
        print(f'{case:15} N={n:6d} 01={med["0.1.0"]/1e6:.5f} 02={med["0.2.0"]/1e6:.5f} 03={med["0.3.0"]/1e6:.5f} ms')
        summary.append(dict(case=case,n=n,median_ns=med,range_ns={v:[min(x),max(x)] for v,x in times.items()}))
assert len(records)==756
(out/'paired-summary.json').write_text(json.dumps(dict(layouts=layouts,summary=summary,measurements=len(records)),indent=2)+'\n')
print('PAIRED_MEASUREMENTS: 756')
print('=== SAME-SESSION COW REGRESSION ===')
cow={}
for version in ('0.2.0','0.3.0'):
    data=subprocess.check_output([versions[version]/'phase05_probe','bench'],text=True,timeout=180)
    (out/f'cow-{version}.csv').write_text(data)
    rows=list(csv.DictReader(x for x in data.splitlines() if not x.startswith('LAYOUT ')))
    assert len(rows)==63
    for case in ('read','write','exclusive'):
        for n in sizes:
            g=[r for r in rows if r['case']==case and int(r['n'])==n]
            assert sorted(int(r['round']) for r in g)==list(range(1,8))
            assert all(int(r['checksum'])==64*(n-(1 if case=='read' else 2)) and int(r['elapsed_ns'])>0 for r in g)
            cow.setdefault((case,n),{})[version]=st.median(int(r['elapsed_ns']) for r in g)
cow_summary=[]
for (case,n),med in cow.items():
    print(f'{case:10} N={n:6d} 02={med["0.2.0"]/1e6:.5f} 03={med["0.3.0"]/1e6:.5f} ms')
    cow_summary.append(dict(case=case,n=n,median_ns=med))
(out/'cow-summary.json').write_text(json.dumps(cow_summary,indent=2)+'\n')
print('COW_REGRESSION_MEASUREMENTS: 126')
print('=== LIFECYCLE MODEL ===')
lines=(out/'lifecycle.csv').read_text().splitlines()
for line in lines:
    if line.startswith('LAYOUT '): print(line)
rows=list(csv.DictReader(x for x in lines if not x.startswith('LAYOUT ')))
assert len(rows)==42
summary=[]
for case in ('ordinary','cycle'):
    for n in (1024,8192,32768):
        g=[r for r in rows if r['case']==case and int(r['n'])==n]
        assert sorted(int(r['round']) for r in g)==list(range(1,8))
        assert all(int(r['collected'])==n for r in g)
        m={k:st.median(int(r[k]) for r in g) for k in ('create_ns','trace_ns','sweep_ns')}
        summary.append(dict(case=case,n=n,**m))
        print(f'{case:9} N={n:6d} create={m["create_ns"]/1e6:.5f} trace={m["trace_ns"]/1e6:.5f} sweep={m["sweep_ns"]/1e6:.5f} ms')
(out/'lifecycle-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print('LIFECYCLE_MEASUREMENTS: 42')
print('TOTAL_MEASUREMENTS: 924')
print('BENCHMARK_CAPTURE: PASS (descriptive; no speed gate)')
