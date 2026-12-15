#!/usr/bin/env python3
"""Record official PHP exits for a fixed R53C2 cohort without changing the parent."""

from argparse import ArgumentParser
import csv
from hashlib import sha256
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import selectors
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from types import ModuleType


PHP_SHA256 = "d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7"
HARNESS_SHA256 = "85649973f913eed643efea6d3289790e08764d249b81e3a37a469b4816e00033"
OFFICIAL_RUNNER_SHA256 = "8c93909ce8a606be3857fee441b99f59266f474ba238da42509a4ea904d0c684"
PREVIOUS_SHA256 = "bd0c7bd7eb10028b32e65f4c04674d5b433c611ad7f17fa4d09020aad6c7c120"
CATALOG_SHA256 = "d717b93d54889a964317b3e1c855f494fffa6e8db21e21c889d4e20a54d892d5"
BASELINE_CASES_SHA256 = "87fac4afd35661e3660a3320ba5413b64725d8e4009912c60ad18bb874c404fb"
COHORT_SHA256 = "d2f0708ecd5aec06b4db5676f868812babb9379ed9f93393b476e707b76115d0"
MAX_COHORT = 512
MAX_PHPT_BYTES = 1024 * 1024
MAX_OUTPUT_BYTES = 4 * 1024 * 1024
TIMEOUT_SECONDS = 2
PHP_FLAGS = ["-n", "-d", "display_errors=1", "-d", "error_reporting=32767", "-d", "log_errors=0"]
AUXILIARY_TOKEN = re.compile(rb"\b(?:include|include_once|require|require_once)\b", re.IGNORECASE)


def digest(data):
    return sha256(data).hexdigest()


def file_digest(path):
    result = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(chunk)
    return result.hexdigest()


def read_bounded(path, maximum):
    with path.open("rb") as stream:
        data = stream.read(maximum + 1)
    if len(data) > maximum:
        raise ValueError(f"Input exceeds its byte limit: {path}")
    return data


def case_path(name):
    relative = PurePosixPath(name)
    if (not name or relative.is_absolute() or ".." in relative.parts
            or "\\" in name or relative.as_posix() != name or relative.suffix != ".phpt"):
        raise ValueError(f"Invalid PHPT identity: {name!r}")
    return relative


def write_json(path, document):
    path.write_text(json.dumps(document, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def run_bounded(command, cwd):
    """Retain bounded byte streams and stop the whole process group on failure."""
    streams = {"stdout": bytearray(), "stderr": bytearray()}
    environment = dict(os.environ, LC_ALL="C")
    process = subprocess.Popen(command, cwd=cwd, stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               env=environment, start_new_session=True)
    failure = None
    deadline = time.monotonic() + TIMEOUT_SECONDS
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(process.stdout, selectors.EVENT_READ, "stdout")
            selector.register(process.stderr, selectors.EVENT_READ, "stderr")
            while selector.get_map():
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    failure = "TIMEOUT"
                    break
                for key, _ in selector.select(min(remaining, 0.1)):
                    chunk = os.read(key.fileobj.fileno(), 65536)
                    if not chunk:
                        selector.unregister(key.fileobj)
                        continue
                    target = streams[key.data]
                    room = MAX_OUTPUT_BYTES - len(target)
                    target.extend(chunk[:room])
                    if len(chunk) > room:
                        failure = "OUTPUT_LIMIT"
                        break
                if failure:
                    break
            if failure is None:
                try:
                    process.wait(timeout=max(0.001, deadline - time.monotonic()))
                except subprocess.TimeoutExpired:
                    failure = "TIMEOUT"
    finally:
        if failure is not None or process.poll() is None:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        process.wait()
        process.stdout.close()
        process.stderr.close()
    return process.returncode, bytes(streams["stdout"]), bytes(streams["stderr"]), failure


def main():
    parser = ArgumentParser(description=__doc__)
    for option in ("php", "runner", "php-test-runner", "tests", "baseline", "previous", "cohort", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    paths = {name: getattr(args, name).resolve(strict=True)
             for name in ("php", "runner", "php_test_runner", "tests", "baseline", "previous", "cohort")}
    out = args.out.resolve()
    if out.exists():
        parser.error("--out must be a new directory")
    for protected in (paths["tests"], paths["baseline"].parent,
                      paths["previous"].parent, paths["runner"].parent):
        if out == protected or protected in out.parents:
            parser.error("--out must be outside the fixed parent and test inputs")
    expected_hashes = {"php": PHP_SHA256, "runner": HARNESS_SHA256,
                       "php_test_runner": OFFICIAL_RUNNER_SHA256, "previous": PREVIOUS_SHA256,
                       "baseline": BASELINE_CASES_SHA256, "cohort": COHORT_SHA256}
    for name, expected in expected_hashes.items():
        if file_digest(paths[name]) != expected:
            raise ValueError(f"Pinned input identity mismatch: {name}")
    snapshots = {name: file_digest(path) for name, path in paths.items() if name != "tests"}
    harness_bytes = read_bounded(paths["runner"], 1024 * 1024)
    if digest(harness_bytes) != HARNESS_SHA256:
        raise ValueError("Harness changed before loading")
    harness = ModuleType("fixed_phpt_progress_r53c2")
    harness.__file__ = str(paths["runner"])
    exec(compile(harness_bytes, str(paths["runner"]), "exec"), vars(harness))
    matcher = harness.load_matcher(paths["php_test_runner"])
    baseline_data = read_bounded(paths["baseline"], 32 * 1024 * 1024)
    if digest(baseline_data) != BASELINE_CASES_SHA256:
        raise ValueError("Fixed R53 case bytes changed before loading")
    baseline = {}
    for line in baseline_data.decode("utf-8").splitlines():
        row = json.loads(line)
        name = row["phpt"]
        case_path(name)
        if name in baseline:
            raise ValueError(f"Duplicate baseline case: {name}")
        baseline[name] = row
    fingerprint = sha256()
    for name, row in sorted(baseline.items()):
        fingerprint.update(f"{name}\0{row['referencia']}\0{row['sha256']}\n".encode())
    if len(baseline) != 5050 or fingerprint.hexdigest() != CATALOG_SHA256:
        raise ValueError("Baseline is not the fixed PHPT catalog")
    previous_bytes = read_bounded(paths["previous"], 4 * 1024 * 1024)
    if digest(previous_bytes) != PREVIOUS_SHA256:
        raise ValueError("Previous exit registry changed before loading")
    previous = json.loads(previous_bytes)
    catalog = {name: row["referencia"] for name, row in baseline.items()}
    _, previous_cases = harness.reference_exits(paths["previous"], PHP_SHA256, catalog)
    if len(previous_cases) != 1138:
        raise ValueError("The fixed R53 exit registry must contain 1138 contracts")
    for name, contract in previous_cases.items():
        if contract["phpt_sha256"] != baseline[name]["sha256"]:
            raise ValueError(f"Old contract does not match the fixed catalog: {name}")
    cohort_data = read_bounded(paths["cohort"], 1024 * 1024)
    if digest(cohort_data) != COHORT_SHA256:
        raise ValueError("Fixed R53C2 cohort bytes changed before loading")
    reader = csv.DictReader(io.StringIO(cohort_data.decode("utf-8-sig")), delimiter="\t")
    if reader.fieldnames != ["group", "phpt", "sha256", "baseline_state", "baseline_blocker"]:
        raise ValueError("Unexpected fixed cohort columns")
    members = list(reader)
    names = [row["phpt"] for row in members]
    if len(names) != 1 or len(names) > MAX_COHORT or len(names) != len(set(names)):
        raise ValueError("Fixed R53C2 cohort must contain 1 distinct PHPT identities")
    pending = {name for name, row in baseline.items() if row["estado"] == "PENDIENTE_SALIDA_REFERENCIA"}
    if len(pending) != 1 or pending != {row["phpt"] for row in members if row["group"] == "pending_reference"}:
        raise ValueError("The pending R53 exit references must form a separate complete cohort group")
    if set(names) & previous_cases.keys():
        raise ValueError("The fixed R53C2 cohort must not overlap the 1138 previous exit contracts")
    for member in members:
        prior = baseline.get(member["phpt"])
        if prior is None:
            raise ValueError(f"Cohort case absent from the fixed catalog: {member['phpt']}")
        blockers = sorted({mode["bloqueo"]["clave"] for mode in prior.get("modos", {}).values() if mode["bloqueo"]})
        if (member["sha256"] != prior["sha256"] or member["baseline_state"] != prior["estado"]
                or member["baseline_blocker"] != " | ".join(blockers)):
            raise ValueError(f"Cohort baseline differs from R53: {member['phpt']}")
    prepared = []
    for name in names:
        relative = case_path(name)
        if name not in baseline:
            raise ValueError(f"Case is not in the fixed catalog: {name}")
        original = (paths["tests"] / relative).resolve(strict=True)
        if paths["tests"] not in original.parents:
            raise ValueError(f"Case escapes the original test tree: {name}")
        data = read_bounded(original, MAX_PHPT_BYTES)
        if digest(data) != baseline[name]["sha256"]:
            raise ValueError(f"Original PHPT identity changed: {name}")
        sections = harness.parse_sections(data)
        configured = harness.ini_flags(sections["INI"]) if "INI" in sections else None
        state, requirements = harness.eligibility(baseline[name]["referencia"], set(sections), configured is not None)
        if state != "MEDIR":
            raise ValueError(f"Case is outside the existing harness contract: {name}: {state}: {requirements}")
        source_name = "FILE" if "FILE" in sections else "FILEEOF"
        source = sections[source_name]
        if source_name == "FILEEOF":
            source = source.rstrip(b"\r\n")
        if AUXILIARY_TOKEN.search(source):
            raise ValueError(f"Standalone recording excludes include/require dependencies: {name}")
        kind, = harness.EXPECTATIONS & sections.keys()
        modes = baseline[name].get("modos", {})
        if set(modes) != set(harness.MODES):
            raise ValueError(f"Baseline has no comparable pair of modes: {name}")
        prepared.append((name, relative, original, data, source, kind,
                         harness.normalize(sections[kind]), configured or []))

    out.mkdir(parents=True, exist_ok=False)
    write_json(out / "inputs.json", {"paths": {n: str(p) for n, p in paths.items()},
                                    "sha256": snapshots, "catalogo_sha256": CATALOG_SHA256,
                                    "php_profile": PHP_FLAGS, "timeout_seconds": TIMEOUT_SECONDS,
                                    "maximum_output_bytes_per_stream": MAX_OUTPUT_BYTES})
    (out / "cohort.tsv").write_bytes(cohort_data)
    rows, additions = [], {}
    status, error = "FAILED", None
    try:
        with TemporaryDirectory(prefix="phpt-reference-r53c2-") as scratch_name:
            scratch = Path(scratch_name)
            for name, relative, original, phpt, source, kind, expected, configured in prepared:
                program = scratch / relative.with_suffix(".php")
                program.parent.mkdir(parents=True, exist_ok=True)
                program.write_bytes(source)
                saved_source = out / "sources" / relative.with_suffix(".php")
                saved_source.parent.mkdir(parents=True, exist_ok=True)
                saved_source.write_bytes(source)
                saved_phpt = out / "phpt" / relative
                saved_phpt.parent.mkdir(parents=True, exist_ok=True)
                saved_phpt.write_bytes(phpt)
                record_dir = out / "cases" / relative
                record_dir.mkdir(parents=True, exist_ok=False)
                command = [str(paths["php"]), *PHP_FLAGS, *configured, str(program)]
                code, stdout, stderr, failure = run_bounded(command, program.parent)
                (record_dir / "stdout.bin").write_bytes(stdout)
                (record_dir / "stderr.bin").write_bytes(stderr)
                (record_dir / "exit.txt").write_text(str(code) + "\n", encoding="ascii")
                record = {"phpt": name, "phpt_sha256": digest(phpt), "source_sha256": digest(source),
                          "baseline_state": baseline[name]["estado"], "reference_status": baseline[name]["referencia"],
                          "command": command, "cwd": str(program.parent), "php_exit": code,
                          "stdout_sha256": digest(stdout), "stderr_sha256": digest(stderr),
                          "stdout_bytes": len(stdout), "stderr_bytes": len(stderr),
                          "expectation_kind": kind, "expectation_sha256": digest(expected),
                          "pattern_matches": None, "failure": failure}
                rows.append(record)
                write_json(record_dir / "result.json", record)
                if failure or not 0 <= code <= 255:
                    raise ValueError(f"Official PHP process failed: {name}: {failure or code}")
                try:
                    matched, = harness.official_matcher(paths["php"], matcher, expected, kind,
                                                        [harness.normalize(stdout + stderr)])
                except Exception as exc:
                    record["failure"] = "MATCHER_ERROR: " + str(exc)
                    write_json(record_dir / "result.json", record)
                    raise
                record["pattern_matches"] = matched
                write_json(record_dir / "result.json", record)
                if not matched:
                    raise ValueError(f"Official PHP output differs from the fixed PHPT expectation: {name}")
                contract = {"exit": code, "phpt_sha256": digest(phpt)}
                if name in previous_cases:
                    if previous_cases[name] != contract:
                        raise ValueError(f"Official measurement differs from an existing exit contract: {name}")
                else:
                    if any(mode["exit_esperado"] not in (None, code) for mode in baseline[name]["modos"].values()):
                        raise ValueError(f"New exit conflicts with the parent harness contract: {name}")
                    additions[name] = contract
                print(f"REFERENCE_CASE\t{name}\t{code}\tPASS", flush=True)
        for name, _, original, phpt, *_ in prepared:
            if file_digest(original) != digest(phpt):
                raise ValueError(f"Original PHPT changed during measurement: {name}")
        for name, expected_hash in snapshots.items():
            if file_digest(paths[name]) != expected_hash:
                raise ValueError(f"Input changed during measurement: {name}")
        if set(additions) != set(names) or len(additions) != 1:
            raise ValueError("The complete fixed R53C2 cohort must yield 1 new official exit contracts")
        expanded = dict(previous)
        expanded["casos"] = dict(previous_cases)
        expanded["casos"].update(additions)
        if any(expanded["casos"][name] != value for name, value in previous_cases.items()):
            raise ValueError("An old official exit contract changed")
        registry = out / "salidas-php-r53c2.json"
        write_json(registry, expanded)
        extension = {"anterior_sha256": PREVIOUS_SHA256, "actual_sha256": file_digest(registry),
                     "casos_agregados": sorted(additions)}
        write_json(out / "ampliacion-registro-salidas.json", extension)
        status = "PASS"
    except Exception as exc:
        error = str(exc)
    finally:
        write_json(out / "measurements.json", rows)
        write_json(out / "status.json", {"status": status, "error": error,
                                        "cohort_cases": len(prepared), "measured_cases": len(rows),
                                        "new_contracts": len(additions), "php_sha256": PHP_SHA256})
        files = sorted(path for path in out.rglob("*") if path.is_file())
        (out / "MANIFEST.sha256").write_text("".join(
            f"{file_digest(path)}  {path.relative_to(out).as_posix()}\n" for path in files), encoding="utf-8")
    if status != "PASS":
        raise ValueError(error)
    print("REFERENCE_EXIT_REGISTRY_ADDITIVE: PASS")
    print("REFERENCE_CASES:", len(rows))
    print("REFERENCE_NEW_CONTRACTS:", len(additions))
    print("REFERENCE_REGISTRY:", out / "salidas-php-r53c2.json")


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    try:
        main()
    except Exception as exc:
        print("REFERENCE_RECORDING_FAILED:", str(exc), file=sys.stderr)
        raise SystemExit(1)
