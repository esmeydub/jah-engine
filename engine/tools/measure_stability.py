"""Same-session A/B of unchanged benchmark bodies; publication gate for PackedValues."""
import csv
import json
import statistics as st
import subprocess
import sys
from pathlib import Path

out, old, new = map(Path, sys.argv[1:4])
versions = {"0.3.0": old, "0.3.1": new}
sizes = (4096, 65536, 262144)
cases = {"phase04_probe": ("bytes_growth", "bytes_reserved", "slots_growth", "slots_reserved"),
         "phase05_probe": ("read", "write", "exclusive"),
         "lifecycle_probe": ("ordinary", "cycle")}
records = []
layouts = {}

def collect(probe, version, session):
    p = subprocess.run([str(versions[version] / probe), "bench"], check=True,
                       capture_output=True, text=True, timeout=180)
    if p.stderr.strip():
        raise RuntimeError(p.stderr)
    (out / f"{probe}-{version}-{session}.csv").write_text(p.stdout)
    layout = [line for line in p.stdout.splitlines() if line.startswith("LAYOUT ")]
    assert "LAYOUT Value size=16 align=8" in layout, (probe, version, layout)
    key = (probe, version)
    if key in layouts:
        assert layouts[key] == layout
    layouts[key] = layout
    rows = list(csv.DictReader(line for line in p.stdout.splitlines() if not line.startswith("LAYOUT ")))
    nsizes = (1024, 8192, 32768) if probe == "lifecycle_probe" else sizes
    assert len(rows) == len(cases[probe]) * len(nsizes) * 7
    for case in cases[probe]:
        for n in nsizes:
            group = [r for r in rows if r["case"] == case and int(r["n"]) == n]
            assert sorted(int(r["round"]) for r in group) == list(range(1, 8))
            if probe == "phase04_probe":
                check = n * sum(b"0123456789abcdef") if case.startswith("bytes") else n * (n-1)//2
                assert all(int(r["checksum"]) == check and int(r["elapsed_ns"]) > 0 for r in group)
            elif probe == "phase05_probe":
                assert all(int(r["checksum"]) == 64*(n-(1 if case == "read" else 2)) and int(r["elapsed_ns"]) > 0 for r in group)
            else:
                assert all(int(r["collected"]) == n and all(int(r[k]) > 0 for k in ("create_ns", "trace_ns", "sweep_ns")) for r in group)
            records.extend(dict(probe=probe, version=version, session=session, **r) for r in group)

for session in range(1,4):
    order = list(versions) if session % 2 else list(reversed(versions))
    for probe in ("phase04_probe", "phase05_probe"):
        for version in order:
            collect(probe, version, session)
    print(f"PAIRED_SESSION {session}/3: PASS", flush=True)
for version in versions:
    collect("lifecycle_probe", version, 1)
assert len(records) == 966
summary = []
gate = []
for probe in cases:
    nsizes = (1024,8192,32768) if probe == "lifecycle_probe" else sizes
    metrics = ("create_ns", "trace_ns", "sweep_ns") if probe == "lifecycle_probe" else ("elapsed_ns",)
    sessions = (1,) if probe == "lifecycle_probe" else (1,2,3)
    for case in cases[probe]:
        for n in nsizes:
            for metric in metrics:
                samples = {v: [] for v in versions}
                ratios = []
                for session in sessions:
                    med = {}
                    for v in versions:
                        data = [int(r[metric]) for r in records if r["probe"] == probe and r["version"] == v and r["case"] == case and int(r["n"]) == n and r["session"] == session]
                        assert len(data) == 7
                        samples[v].extend(data)
                        med[v] = st.median(data)
                    ratios.append(med["0.3.1"] / med["0.3.0"])
                p50 = {v: st.median(s) for v,s in samples.items()}
                ratio = st.median(ratios)
                threshold = None
                if n >= 65536 and probe == "phase04_probe":
                    threshold = .90 if case.startswith("slots") else 1.15
                elif n >= 65536 and probe == "phase05_probe" and case == "write":
                    threshold = 1.15
                row = dict(probe=probe, case=case, n=n, metric=metric, median_ns=p50,
                           session_ratios=ratios, median_ratio=ratio,
                           threshold=threshold, passed=None if threshold is None else ratio <= threshold)
                summary.append(row)
                if threshold is not None:
                    gate.append(row)
                label = "DESCRIPTIVE" if threshold is None else ("PASS" if row["passed"] else "FAIL")
                print(f"{case:15} {n:6d} {metric:10} old={p50['0.3.0']/1e6:.6f} new={p50['0.3.1']/1e6:.6f} ms ratio={ratio:.4f} {label}")
assert len(gate) == 10
ok = all(row["passed"] for row in gate)
(out / "stability-summary.json").write_text(json.dumps(dict(measurements=len(records), layouts={f"{p}/{v}":x for (p,v),x in layouts.items()}, results=summary, gate="PASS" if ok else "REJECT"), indent=2)+"\n")
print(f"MEASUREMENTS: {len(records)}")
print("PACKED_PERFORMANCE_GATE:", "PASS" if ok else "REJECT")
sys.exit(0 if ok else 3)
