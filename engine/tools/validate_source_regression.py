"""Legacy observations plus mandatory fixed-batch exclusive-write gate."""
import csv
import os
import hashlib
import json
import statistics as st
import subprocess
import sys
from pathlib import Path

out, old, new = map(Path, sys.argv[1:4])
previous = Path(sys.argv[4])
prior = json.loads(previous.read_text())
assert prior["gate"] == "PASS" and prior["measurements"] == 4536
(out / "prior-validated-regression.json").write_bytes(previous.read_bytes())
print("PRIOR_VALIDATED_REGRESSION_PRESERVED",flush=True)
allowed = sorted(os.sched_getaffinity(0))
cpu = next((c for c in allowed if c != 0), allowed[0])
os.sched_setaffinity(0, {cpu})
assert os.sched_getaffinity(0) == {cpu}
print(f"BENCHMARK_CPU_AFFINITY: {cpu}; ORIGINAL_ALLOWED: {allowed}", flush=True)
# Fixed design before seeing results: 6 sessions, ABBA/BAAB, 2 runs/version/session.
# A/A and B/B controls quantify repeatability without changing the A/B threshold.

base_version, candidate_version = sys.argv[5:7]
assert base_version != candidate_version
versions = {base_version: old, candidate_version: new}
sizes = (4096, 65536, 262144)
cases = {"phase04_probe": ("bytes_growth", "bytes_reserved", "slots_growth", "slots_reserved"),
         "phase05_probe": ("read", "write", "exclusive"),
         "lifecycle_probe": ("ordinary", "cycle")}
records = []
layouts = {}

def collect(probe, version, session, run):
    p = subprocess.run([str(versions[version] / probe), "bench"], check=True,
                       capture_output=True, text=True, timeout=180)
    if p.stderr.strip():
        raise RuntimeError(p.stderr)
    (out / f"{probe}-{version}-{session}-{run}.csv").write_text(p.stdout)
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
            records.extend(dict(probe=probe, version=version, session=session, run=run, **r) for r in group)

binary_hashes = {f"{v}/{probe}": hashlib.sha256((path/probe).read_bytes()).hexdigest() for v,path in versions.items() for probe in cases}
(out / "regression-binaries.json").write_text(json.dumps(binary_hashes, indent=2)+"\n")
for session in range(1,7):
    a,b = versions
    order = (a,b,b,a) if session % 2 else (b,a,a,b)
    for probe in cases:
        for run, version in enumerate(order, 1):
            collect(probe, version, session, run)
    print(f"PAIRED_SESSION {session}/6: PASS ({','.join(order)})", flush=True)
assert len(records) == 4536
summary = []
gate = []
for probe in cases:
    nsizes = (1024,8192,32768) if probe == "lifecycle_probe" else sizes
    metrics = ("create_ns", "trace_ns", "sweep_ns") if probe == "lifecycle_probe" else ("elapsed_ns",)
    sessions = range(1,7)
    for case in cases[probe]:
        for n in nsizes:
            for metric in metrics:
                samples = {v: [] for v in versions}
                ratios = []
                controls = {v: [] for v in versions}
                for session in sessions:
                    med = {}
                    for v in versions:
                        data = [int(r[metric]) for r in records if r["probe"] == probe and r["version"] == v and r["case"] == case and int(r["n"]) == n and r["session"] == session]
                        assert len(data) == 14
                        runs = sorted({r["run"] for r in records if r["probe"] == probe and r["version"] == v and r["case"] == case and int(r["n"]) == n and r["session"] == session})
                        assert len(runs) == 2
                        med_runs = [st.median(int(r[metric]) for r in records if r["probe"] == probe and r["version"] == v and r["case"] == case and int(r["n"]) == n and r["session"] == session and r["run"] == run) for run in runs]
                        controls[v].append(max(med_runs)/min(med_runs))
                        samples[v].extend(data)
                        med[v] = st.median(data)
                    ratios.append(med[candidate_version] / med[base_version])
                p50 = {v: st.median(s) for v,s in samples.items()}
                ratio = st.median(ratios)
                threshold = None
                if n >= 65536 and probe == "phase04_probe":
                    threshold = 1.15
                elif n >= 65536 and probe == "phase05_probe" and case == "write":
                    threshold = 1.15
                elif probe == "phase05_probe" and case == "exclusive":
                    # Preserve the approved exclusive-write fast path.
                    threshold = 1.15
                repeatability = {v: st.median(c) for v,c in controls.items()}
                stable = all(x <= 1.15 for x in repeatability.values())
                row = dict(probe=probe, case=case, n=n, metric=metric, median_ns=p50,
                           session_ratios=ratios, median_ratio=ratio,
                           threshold=threshold, repeatability_ratios=controls, repeatability_median=repeatability,
                           repeatability_passed=None if threshold is None else stable,
                           passed=None if threshold is None else ratio <= threshold and stable)
                summary.append(row)
                if threshold is not None:
                    gate.append(row)
                label = "DESCRIPTIVE" if threshold is None else ("PASS" if row["passed"] else "UNSTABLE" if not stable else "FAIL")
                print(f"{case:15} {n:6d} {metric:10} old={p50[base_version]/1e6:.6f} new={p50[candidate_version]/1e6:.6f} ms ratio={ratio:.4f} AA={repeatability[base_version]:.4f} BB={repeatability[candidate_version]:.4f} {label}")
assert len(gate) == 13
# Legacy 64-iteration measurements remain complete and retain their original verdict.
# Only their exclusive-write gate is superseded by the qualified longer-window protocol.
legacy_gate = list(gate)
legacy_ok = all(row["passed"] for row in legacy_gate)
for row in summary:
    if row["probe"] == "phase05_probe" and row["case"] == "exclusive":
        row["publication_role"] = "LEGACY_64_SUPERSEDED"
gate = [row for row in legacy_gate if row["case"] != "exclusive"]
assert len(gate) == 10
batch = json.loads((out / "exclusive-batch-regression.json").read_text())
assert batch["protocol"] == "EXCLUSIVE_FIXED_BATCH_V1"
assert batch["iterations"] == 65536 and batch["sessions"] == 6 and batch["reps_per_run"] == 7
assert batch["qualification"]["gate"] == "PASS" and batch["gate"] == "PASS"
assert batch["comparison"]["measurements"] == 504 and batch["qualification"]["measurements"] == 504
new_gate = batch["comparison"]["results"]
assert {r["n"] for r in new_gate} == set(sizes) and len(new_gate) == 3
assert all(r["threshold"] == 1.15 and set(r["median_ns"]) == set(versions) for r in new_gate)
gate.extend(new_gate)
assert len(gate) == 13
ok = all(row["passed"] for row in gate)
print("LEGACY_64_ITERATION_GATE:", "PASS" if legacy_ok else "REJECT", "(retained evidence; exclusive gate superseded)")
(out / "segments-regression.json").write_text(json.dumps(dict(measurements=len(records), protocol="6 sessions ABBA/BAAB", cpu=cpu, original_allowed=allowed, binary_hashes=binary_hashes, layouts={f"{p}/{v}":x for (p,v),x in layouts.items()}, results=summary, legacy_gate="PASS" if legacy_ok else "REJECT", publication_criteria=gate, exclusive_protocol=batch["protocol"], exclusive_measurements=1008, gate="PASS" if ok else "REJECT"), indent=2)+"\n")
print(f"MEASUREMENTS: {len(records)}")
print("PREVIOUS_WORKLOAD_REGRESSION_GATE:", "PASS" if ok else "REJECT")
sys.exit(0 if ok else 3)
