#!/usr/bin/env python3
"""Audit a completed R35 PHPT run; never execute PHP or the Rust candidate.

The immutable R34C JSONL is the comparison authority.  Reported changes are
checked against independently calculated transitions, and new PHP exit contracts
must be exactly the successful measurements of the fixed recording cohort.
"""

from argparse import ArgumentParser
from collections import Counter
import csv
from hashlib import sha256
import io
import json
from pathlib import Path, PurePosixPath
import re
import sys


PROTOCOL = "zend-8.4.27-phpt-v4"
PHP_SHA256 = "d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7"
HARNESS_SHA256 = "85649973f913eed643efea6d3289790e08764d249b81e3a37a469b4816e00033"
RUNNER_SHA256 = "8c93909ce8a606be3857fee441b99f59266f474ba238da42509a4ea904d0c684"
PREVIOUS_SHA256 = "be8bb7eeaed23a2620e46afa6734bece805bc66ead7b5089b77b492589b96d3f"
CATALOG_SHA256 = "d717b93d54889a964317b3e1c855f494fffa6e8db21e21c889d4e20a54d892d5"
BASELINE_CASES_SHA256 = "b7c50a37477d4252f142eb7f0589fcce85a084e82376d68541dcd807dadf0ea2"
BASELINE_SUMMARY_SHA256 = "07c9867c983c6c1ca874d0e211a13d018cc8980af989e3648d0342f0618b252a"
BASELINE_MANIFEST_SHA256 = "07ebbcf0cab76f8e714540795c9e180f69d1860d701dd6033e88e7dc5adc2309"
COHORT_SHA256 = "bee3f4ba616d3be53eab0e3a9e19a8adcdaf020593fbd63c9a835817b90acbc8"
MODES = ("contiguous", "segmented")
MEASURED = {"PASS", "RECHAZO_FUENTE", "ERROR_EJECUCION", "SALIDA_DISTINTA",
            "FALLO_PROCESO", "TIMEOUT", "DIFERENCIA_ENTRE_MODOS",
            "ERROR_COMPARADOR", "PENDIENTE_SALIDA_REFERENCIA"}
REFERENCE_COUNTS = {"PASSED": 4920, "SKIPPED": 129, "XFAILED": 1}
HARNESS_FILES = {"INFORME.md", "bloqueos.tsv", "resumen.json", "casos.tsv",
                 "cambios.tsv", "cambios.json", "casos.jsonl"}
PHP_FLAGS = ["-n", "-d", "display_errors=1", "-d", "error_reporting=32767", "-d", "log_errors=0"]
MAX_JSON_BYTES = 64 * 1024 * 1024
MAX_OUTPUT_BYTES = 4 * 1024 * 1024
MAX_MANIFEST_BYTES = 2 * 1024 * 1024
HEX64 = re.compile(r"[0-9a-f]{64}\Z")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"Duplicate JSON key: {key}")
        result[key] = value
    return result


def parse_json(data):
    return json.loads(data.decode("utf-8"), object_pairs_hook=unique_object,
                      parse_constant=lambda value: (_ for _ in ()).throw(ValueError(f"Invalid JSON constant: {value}")))


def relative_path(name, phpt=False):
    require(isinstance(name, str), "Relative identity must be a string")
    path = PurePosixPath(name)
    require(name and not path.is_absolute() and ".." not in path.parts
            and "\\" not in name and path.as_posix() == name
            and all(ord(character) >= 32 for character in name), f"Invalid relative identity: {name!r}")
    if phpt:
        require(path.suffix == ".phpt", f"Invalid PHPT identity: {name}")
    return path


def blockers(row):
    if row["estado"] == "PENDIENTE_ARNES":
        return ["Arnés: " + feature for feature in row["requisitos"]]
    return sorted({mode["bloqueo"]["clave"] for mode in row.get("modos", {}).values() if mode["bloqueo"]})


def mode_states(row):
    return {name: mode["estado"] for name, mode in row.get("modos", {}).items()}


def normalize(data):
    return data.strip(b" \t\n\r\x00\x0b").replace(b"\r\n", b"\n")


def phpt_sections(data):
    """Read saved original bytes with the fixed harness's LF/FILE semantics."""
    sections, active, done = {}, None, False
    lines = data.split(b"\n")
    for index, line in enumerate(lines):
        if index + 1 != len(lines):
            line += b"\n"
        elif not line:
            break
        header = re.match(rb"^--([_A-Z]+)--", line)
        if header:
            active = header.group(1).decode("ascii")
            require(active not in sections, f"Duplicate PHPT section: {active}")
            sections[active], done = bytearray(), False
            continue
        if active is not None and not done:
            sections[active].extend(line)
            done = active == "FILE" and re.fullmatch(rb"^===DONE===\s*$", line) is not None
    return {name: bytes(body) for name, body in sections.items()}


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def write_tsv(path, rows):
    with path.open("w", encoding="utf-8", newline="") as stream:
        csv.writer(stream, delimiter="\t").writerows(rows)


class Audit:
    def __init__(self):
        self.checks = []
        self.snapshots = {}

    def remember(self, path, value, maximum):
        path = path.resolve(strict=True)
        if path in self.snapshots:
            require(self.snapshots[path][0] == value, f"Input changed while reading: {path}")
        self.snapshots[path] = (value, maximum)
        return value

    def read(self, path, maximum=MAX_JSON_BYTES):
        require(path.is_file() and not path.is_symlink(), f"Expected a regular input file: {path}")
        with path.open("rb") as stream:
            data = stream.read(maximum + 1)
        require(len(data) <= maximum, f"Input exceeds byte limit: {path}")
        self.remember(path, digest(data), maximum)
        return data

    def file_hash(self, path, maximum=MAX_JSON_BYTES):
        require(path.is_file() and not path.is_symlink(), f"Expected a regular input file: {path}")
        result, size = sha256(), 0
        with path.open("rb") as stream:
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                size += len(chunk)
                require(size <= maximum, f"Input exceeds byte limit: {path}")
                result.update(chunk)
        return self.remember(path, result.hexdigest(), maximum)

    def json(self, path, maximum=MAX_JSON_BYTES):
        return parse_json(self.read(path, maximum))

    def check(self, name, action):
        try:
            value = action()
            self.checks.append({"check": name, "status": "PASS"})
            return value
        except Exception as error:
            self.checks.append({"check": name, "status": "FAIL", "error": str(error)})
            return None

    def unchanged(self):
        for path, (expected, maximum) in list(self.snapshots.items()):
            require(self.file_hash(path, maximum) == expected, f"Input changed during audit: {path}")


def verify_manifest(audit, root, expected_names=None):
    entries = {}
    for line in audit.read(root / "MANIFEST.sha256", MAX_MANIFEST_BYTES).decode("utf-8").splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  (.+)", line)
        require(match is not None, f"Malformed manifest line in {root}")
        value, name = match.groups()
        relative_path(name)
        require(name != "MANIFEST.sha256" and name not in entries, f"Duplicate/self manifest entry: {name}")
        entries[name] = value
    require(0 < len(entries) <= 10000, f"Manifest entry limit: {root}")
    actual = set()
    for path in root.rglob("*"):
        require(not path.is_symlink(), f"Symlink in evidence tree: {path}")
        if path.is_dir():
            continue
        require(path.is_file(), f"Non-regular evidence entry: {path}")
        if path.name != "MANIFEST.sha256" or path.parent != root:
            actual.add(path.relative_to(root).as_posix())
        require(len(actual) <= 10000, f"Evidence file count limit: {root}")
    require(actual == set(entries), f"Manifest does not cover the exact evidence tree: {root}")
    if expected_names is not None:
        require(set(entries) == expected_names, f"Evidence file set differs from its producer contract: {root}")
    for name, expected in entries.items():
        require(audit.file_hash(root / name) == expected, f"Manifest hash mismatch: {root / name}")
    return entries


def load_run(audit, root, baseline=False):
    summary_data = audit.read(root / "resumen.json", 1024 * 1024)
    cases_data = audit.read(root / "casos.jsonl")
    if baseline:
        require(digest(summary_data) == BASELINE_SUMMARY_SHA256, "R34C summary bytes differ from the supplied parent")
        require(digest(cases_data) == BASELINE_CASES_SHA256, "R34C case bytes differ from the supplied parent")
        require(digest(audit.read(root / "MANIFEST.sha256", MAX_MANIFEST_BYTES)) == BASELINE_MANIFEST_SHA256,
                "R34C PHPT manifest differs from the supplied parent")
    summary = parse_json(summary_data)
    rows = {}
    for line in cases_data.splitlines():
        require(len(line) <= 1024 * 1024, "PHPT JSONL row exceeds its byte limit")
        row = parse_json(line)
        name = row["phpt"]
        relative_path(name, phpt=True)
        require(name not in rows, f"Duplicate PHPT row: {name}")
        require(len(rows) < 5050, "PHPT catalog contains too many rows")
        rows[name] = row
    return summary, rows


def validate_run(summary, rows, baseline=False):
    require(summary["protocolo"] == PROTOCOL and summary["referencia"] == "PHP 8.4.27", "Unexpected PHPT protocol/reference")
    require(len(rows) == 5050 and list(rows) == sorted(rows), "Catalog must contain the fixed 5050 sorted identities")
    require(dict(Counter(row["referencia"] for row in rows.values())) == REFERENCE_COUNTS, "Reference status counts changed")
    fingerprint = sha256()
    for name, row in rows.items():
        require(HEX64.fullmatch(row["sha256"]) is not None, f"Invalid PHPT hash: {name}")
        fingerprint.update(f"{name}\0{row['referencia']}\0{row['sha256']}\n".encode())
        require(isinstance(row["secciones"], list) and isinstance(row["requisitos"], list), f"Malformed sections/requirements: {name}")
        modes = row.get("modos", {})
        if row["estado"] not in MEASURED:
            wanted = "PENDIENTE_ARNES" if row["referencia"] == "PASSED" else "REFERENCIA_" + row["referencia"]
            require(row["estado"] == wanted and not modes, f"Unmeasured case has an invalid state/modes: {name}")
            continue
        require(row["referencia"] == "PASSED" and set(modes) == set(MODES), f"Measured case lacks its reference/two modes: {name}")
        require(row["expectativa"] in {"EXPECT", "EXPECTF", "EXPECTREGEX"}
                and HEX64.fullmatch(row["expectativa_sha256"]) is not None, f"Invalid expectation identity: {name}")
        for label, mode in modes.items():
            require(mode["estado"] in MEASURED - {"DIFERENCIA_ENTRE_MODOS"}, f"Invalid individual mode state: {name}/{label}")
            require(mode["patron_coincide"] is None or type(mode["patron_coincide"]) is bool, f"Invalid match flag: {name}/{label}")
            require(mode["exit"] is None or type(mode["exit"]) is int, f"Invalid process exit: {name}/{label}")
            require(mode["exit_esperado"] is None or (type(mode["exit_esperado"]) is int and 0 <= mode["exit_esperado"] <= 255), f"Invalid expected exit: {name}/{label}")
            for stream in ("salida", "stdout", "stderr"):
                require(HEX64.fullmatch(mode[stream + "_sha256"]) is not None, f"Invalid output hash: {name}/{label}")
                prefix = mode[stream + "_prefijo_hex"]
                require(isinstance(prefix, str) and len(prefix) <= 400 and len(prefix) % 2 == 0
                        and re.fullmatch(r"[0-9a-f]*", prefix) is not None, f"Invalid output prefix: {name}/{label}")
                if len(prefix) < 400:
                    require(digest(bytes.fromhex(prefix)) == mode[stream + "_sha256"], f"Short output prefix/hash mismatch: {name}/{label}/{stream}")
            stdout = bytes.fromhex(mode["stdout_prefijo_hex"])
            stderr = bytes.fromhex(mode["stderr_prefijo_hex"])
            require((stdout + stderr)[:200].hex() == mode["salida_prefijo_hex"], f"Combined output prefix contradicts the two streams: {name}/{label}")
            if len(stdout) < 200 and len(stderr) < 200:
                require(digest(stdout + stderr) == mode["salida_sha256"], f"Combined short output hash contradicts the two streams: {name}/{label}")
            for empty, nonempty in (("stdout", "stderr"), ("stderr", "stdout")):
                if mode[empty + "_sha256"] == digest(b""):
                    require(mode["salida_sha256"] == mode[nonempty + "_sha256"], f"Combined hash contradicts an empty stream: {name}/{label}")
            if mode["estado"] == "PASS":
                require(mode["patron_coincide"] is True and mode["exit_esperado"] is not None
                        and mode["exit"] == mode["exit_esperado"] and mode["bloqueo"] is None,
                        f"PASS lacks a matching official output/exit contract: {name}/{label}")
                require(mode["exit"] == 0 or not stderr.startswith((b"unexpected argument\n", b"unknown or duplicate option\n",
                        b"usage: php_rust", b"regular file required\n")), f"A CLI invocation rejection was counted as PASS: {name}/{label}")
            else:
                require(isinstance(mode["bloqueo"], dict) and isinstance(mode["bloqueo"].get("clave"), str), f"Missing blocker: {name}/{label}")
        states = {mode["estado"] for mode in modes.values()}
        expected_state = next(iter(states)) if len(states) == 1 else "DIFERENCIA_ENTRE_MODOS"
        require(row["estado"] == expected_state, f"Aggregate and individual states disagree: {name}")
        require((row["error_comparador"] is not None) == any(mode["patron_coincide"] is None for mode in modes.values()),
                f"Comparator error flag contradicts its match results: {name}")
        same_output = len({(mode["stdout_sha256"], mode["stderr_sha256"]) for mode in modes.values()}) == 1
        require(type(row["misma_salida_en_ambos_modos"]) is bool and row["misma_salida_en_ambos_modos"] == same_output,
                f"Output agreement flag contradicts output hashes: {name}")
    require(fingerprint.hexdigest() == CATALOG_SHA256 == summary["identidad"]["catalogo_sha256"], "Catalog fingerprint changed")
    states = dict(sorted(Counter(row["estado"] for row in rows.values()).items()))
    executed = sum(count for state, count in states.items() if state in MEASURED)
    require(executed == 4610 and states.get("PENDIENTE_ARNES") == 310, "Executed/harness-pending population changed")
    for key, expected in {"catalogo": 5050, "objetivo": 4920, "ejecutados": executed, "pasan": states.get("PASS", 0),
                          "ini_ejecutados": sum("ini" in row for row in rows.values()),
                          "ini_aprobados": sum("ini" in row and row["estado"] == "PASS" for row in rows.values())}.items():
        require(type(summary[key]) is int and summary[key] == expected, f"Summary count mismatch: {key}")
    require(all(type(value) is int for value in summary["estados"].values()) and summary["estados"] == states,
            "Summary state counts contradict the JSONL")
    require(summary["porcentaje_zend_confirmado"] == round(100 * states.get("PASS", 0) / 4920, 4)
            and summary["cuota_catalogo_ejecutada"] == round(100 * executed / 4920, 4), "Summary percentages contradict the JSONL")
    if baseline:
        require(states.get("PASS") == 602, "R34C must have exactly 602 passing PHPT")


def verify_run_tables(audit, root, rows):
    cases = [["estado", "phpt", "referencia", "contiguo", "segmentado", "línea", "columna_bytes", "token", "bloqueos"]]
    backlog = {}
    for name, row in rows.items():
        modes = row.get("modos", {})
        location = modes.get("contiguous", {}).get("bloqueo") or {}
        keys = blockers(row)
        cases.append([row["estado"], name, row["referencia"], *[modes.get(mode, {}).get("estado", "") for mode in MODES],
                      *[str(location.get(field, "")) for field in ("línea", "columna_bytes", "token")], " | ".join(keys)])
        for key in keys:
            backlog.setdefault(key, []).append(name)
    blocked = [["bloqueo", "casos", "phpt"]]
    blocked.extend([key, str(len(names)), name] for key, names in sorted(backlog.items(), key=lambda item: (-len(item[1]), item[0])) for name in names)
    for filename, expected in (("casos.tsv", cases), ("bloqueos.tsv", blocked)):
        actual = list(csv.reader(io.StringIO(audit.read(root / filename).decode("utf-8")), delimiter="\t"))
        require(actual == expected, f"Human-readable {filename} contradicts the case JSONL")


def compare_identity(previous_summary, current_summary, old, current):
    before, after = previous_summary["identidad"], current_summary["identidad"]
    require(set(before) == set(after), "Identity field set changed")
    for key in before.keys() - {"rust_sha256", "salidas_php_sha256"}:
        require(type(before[key]) is type(after[key]) and before[key] == after[key], f"Fixed identity changed: {key}")
    require(set(old) == set(current), "PHPT identities were added or removed")
    for name, row in current.items():
        for key in ("phpt", "sha256", "referencia", "secciones", "requisitos", "expectativa", "expectativa_sha256", "ini"):
            require((key in row, row.get(key)) == (key in old[name], old[name].get(key)), f"Fixed case contract changed: {name}/{key}")
        require(set(row.get("modos", {})) == set(old[name].get("modos", {})), f"Measured mode set changed: {name}")


def load_cohort(audit, path, baseline):
    data = audit.read(path, 1024 * 1024)
    require(digest(data) == COHORT_SHA256, "Cohort bytes differ from the fixed R35 cohort")
    reader = csv.DictReader(io.StringIO(data.decode("utf-8-sig")), delimiter="\t")
    require(reader.fieldnames == ["group", "phpt", "sha256", "baseline_state", "baseline_blocker"], "Unexpected cohort columns")
    rows = list(reader)
    names = [row["phpt"] for row in rows]
    require(len(rows) == 100 and len(set(names)) == 100, "The fixed R35 cohort must contain 100 distinct cases")
    for row in rows:
        name = row["phpt"]
        relative_path(name, phpt=True)
        require(name in baseline, f"Cohort case absent from the fixed catalog: {name}")
        previous = baseline[name]
        require(row["sha256"] == previous["sha256"] and row["baseline_state"] == previous["estado"]
                and row["baseline_blocker"] == " | ".join(blockers(previous)), f"Cohort baseline differs from R34C: {name}")
        require(previous["referencia"] == "PASSED" and set(previous.get("modos", {})) == set(MODES), f"Cohort case was not eligible in R34C: {name}")
    pending = {name for name, row in baseline.items() if row["estado"] == "PENDIENTE_SALIDA_REFERENCIA"}
    require(len(pending) == 4 and pending == {row["phpt"] for row in rows if row["group"] == "pending_reference"},
            "The four pending R34C exit references must form a separate complete cohort group")
    return data, rows


def registry(audit, path, baseline):
    data = audit.read(path, 4 * 1024 * 1024)
    document = parse_json(data)
    require(document["php_sha256"] == PHP_SHA256 and isinstance(document["casos"], dict), "Exit registry has another PHP identity/schema")
    for name, contract in document["casos"].items():
        relative_path(name, phpt=True)
        require(name in baseline and baseline[name]["referencia"] == "PASSED", f"Exit contract is outside the reference PASSED catalog: {name}")
        require(set(contract) == {"exit", "phpt_sha256"} and type(contract["exit"]) is int and 0 <= contract["exit"] <= 255
                and contract["phpt_sha256"] == baseline[name]["sha256"], f"Invalid PHPT exit contract: {name}")
    return digest(data), document


def check_recording(audit, root, previous_path, cohort_data, cohort_rows, baseline):
    names = [row["phpt"] for row in cohort_rows]
    files = {"inputs.json", "cohort.tsv", "measurements.json", "status.json", "salidas-php-r35.json", "ampliacion-registro-salidas.json"}
    for name in names:
        files.add("phpt/" + name)
        files.add("sources/" + PurePosixPath(name).with_suffix(".php").as_posix())
        files.update("cases/" + name + "/" + part for part in ("stdout.bin", "stderr.bin", "exit.txt", "result.json"))
    verify_manifest(audit, root, files)
    previous_hash, previous = registry(audit, previous_path, baseline)
    current_hash, current = registry(audit, root / "salidas-php-r35.json", baseline)
    require(previous_hash == PREVIOUS_SHA256, "The previous exit registry is not the exact supplied original")
    old, new = previous["casos"], current["casos"]
    require(len(old) == 438 and len(new) == 538, "Exit registry must grow from 438 to 538 contracts")
    require(not set(names) & old.keys(), "The fixed R35 cohort overlaps the previous exit registry")
    require({key: value for key, value in previous.items() if key != "casos"}
            == {key: value for key, value in current.items() if key != "casos"}, "Registry metadata changed")
    require(all(new.get(name) == value for name, value in old.items()), "A previous official exit contract was changed/removed")
    additions = sorted(new.keys() - old.keys())
    require(len(additions) == 100 and set(additions) == set(names), "New exit contracts are not exactly the 100 newly measured cohort entries")
    inputs = audit.json(root / "inputs.json", 1024 * 1024)
    wanted = {"php": PHP_SHA256, "runner": HARNESS_SHA256, "php_test_runner": RUNNER_SHA256,
              "baseline": BASELINE_CASES_SHA256, "previous": PREVIOUS_SHA256, "cohort": COHORT_SHA256}
    require(inputs["sha256"] == wanted and inputs["catalogo_sha256"] == CATALOG_SHA256, "Recorder input identities differ from the fixed contract")
    require(inputs["php_profile"] == PHP_FLAGS and inputs["timeout_seconds"] == 2
            and inputs["maximum_output_bytes_per_stream"] == MAX_OUTPUT_BYTES, "Recorder execution profile changed")
    require(audit.read(root / "cohort.tsv", 1024 * 1024) == cohort_data, "Recorder measured a different cohort")
    measurements = audit.json(root / "measurements.json")
    require(isinstance(measurements, list) and [row["phpt"] for row in measurements] == names, "Recorder measurements omit/reorder/duplicate the fixed cohort")
    for row in measurements:
        name = row["phpt"]
        prior, contract = baseline[name], new[name]
        require(row["reference_status"] == "PASSED" and row["baseline_state"] == prior["estado"]
                and row["phpt_sha256"] == prior["sha256"], f"Recorder case identity mismatch: {name}")
        require(row["pattern_matches"] is True and row["failure"] is None
                and type(row["php_exit"]) is int and row["php_exit"] == contract["exit"], f"Exit contract lacks a successful PHP measurement: {name}")
        require(row["expectation_kind"] == prior["expectativa"] and row["expectation_sha256"] == prior["expectativa_sha256"], f"Recorder expectation changed: {name}")
        original = audit.read(root / "phpt" / name, 1024 * 1024)
        require(digest(original) == prior["sha256"], f"Saved original PHPT differs from the fixed catalog: {name}")
        sections = phpt_sections(original)
        require(sorted(sections) == prior["secciones"], f"Saved PHPT sections differ from the fixed catalog: {name}")
        expected = normalize(sections[row["expectation_kind"]])
        require(digest(expected) == prior["expectativa_sha256"], f"Saved PHPT expectation differs from R34C: {name}")
        source_name = "FILE" if "FILE" in sections else "FILEEOF"
        expected_source = sections[source_name]
        if source_name == "FILEEOF":
            expected_source = expected_source.rstrip(b"\r\n")
        case = root / "cases" / name
        require(audit.json(case / "result.json", 1024 * 1024) == row, f"Recorder result/measurement mismatch: {name}")
        outputs = []
        for stream in ("stdout", "stderr"):
            data = audit.read(case / (stream + ".bin"), MAX_OUTPUT_BYTES)
            outputs.append(data)
            require(type(row[stream + "_bytes"]) is int and row[stream + "_bytes"] == len(data)
                    and row[stream + "_sha256"] == digest(data), f"Recorder output/hash/length mismatch: {name}/{stream}")
        if row["expectation_kind"] == "EXPECT":
            require(normalize(b"".join(outputs)) == expected, f"Recorder literal EXPECT does not match its saved output: {name}")
        require(audit.read(case / "exit.txt", 32) == (str(row["php_exit"]) + "\n").encode("ascii"), f"Recorder process exit mismatch: {name}")
        source = root / "sources" / PurePosixPath(name).with_suffix(".php")
        saved_source = audit.read(source, 1024 * 1024)
        require(saved_source == expected_source and digest(saved_source) == row["source_sha256"], f"Recorder source is not the fixed PHPT's FILE/FILEEOF: {name}")
        command = row["command"]
        ini = [part for value in prior.get("ini", []) for part in ("-d", value)]
        require(isinstance(command, list) and command[:-1] == [inputs["paths"]["php"], *PHP_FLAGS, *ini], f"Recorder command profile mismatch: {name}")
        program = PurePosixPath(command[-1])
        suffix = PurePosixPath(name).with_suffix(".php").parts
        require(program.is_absolute() and program.parts[-len(suffix):] == suffix
                and str(program.parent) == row["cwd"], f"Recorder PHP filename/cwd contract mismatch: {name}")
        require(all(mode["exit_esperado"] in (None, row["php_exit"]) for mode in prior["modos"].values()), f"Measured exit changes the previous harness contract: {name}")
    status = audit.json(root / "status.json", 1024 * 1024)
    require(status == {"status": "PASS", "error": None, "cohort_cases": 100, "measured_cases": 100,
                       "new_contracts": len(additions), "php_sha256": PHP_SHA256}, "Recorder did not finish with the complete successful cohort")
    extension = {"anterior_sha256": previous_hash, "actual_sha256": current_hash, "casos_agregados": additions}
    require(audit.json(root / "ampliacion-registro-salidas.json", 1024 * 1024) == extension, "Recorder extension description is not exact")
    return current, extension


def transitions(old, current):
    updates, gains, losses, mode_losses = [], [], [], []
    matrix = Counter()
    for name in sorted(old):
        before, after = old[name], current[name]
        matrix[(before["estado"], after["estado"])] += 1
        old_modes, new_modes = mode_states(before), mode_states(after)
        if before["estado"] == "PASS" and after["estado"] != "PASS":
            losses.append(name)
        if before["estado"] != "PASS" and after["estado"] == "PASS":
            gains.append(name)
        for mode, state in old_modes.items():
            if state == "PASS" and new_modes.get(mode) != "PASS":
                mode_losses.append({"phpt": name, "mode": mode, "anterior": state, "actual": new_modes.get(mode)})
        previous_blockers, current_blockers = blockers(before), blockers(after)
        if before["estado"] != after["estado"] or previous_blockers != current_blockers or old_modes != new_modes:
            kind = "GANADA" if after["estado"] == "PASS" else "REGRESION" if before["estado"] == "PASS" else "CAMBIO"
            updates.append({"phpt": name, "tipo": kind, "anterior": before["estado"], "actual": after["estado"],
                            "bloqueo_anterior": previous_blockers, "bloqueo_actual": current_blockers})
    pending = [name for name in gains if old[name]["estado"] == "PENDIENTE_SALIDA_REFERENCIA"]
    other = [name for name in gains if old[name]["estado"] != "PENDIENTE_SALIDA_REFERENCIA"]
    return {"cambios": updates, "totales": dict(Counter(row["tipo"] for row in updates)),
            "ganadas": gains, "perdidas": losses, "perdidas_por_modo": mode_losses,
            "ganadas_desde_pendiente_referencia": pending, "ganadas_desde_otros_estados": other,
            "clasificacion": "Los grupos describen el estado R34C de origen; no atribuyen causalidad a los cambios de código.",
            "transiciones_estado": [{"anterior": before, "actual": after, "casos": count}
                                     for (before, after), count in sorted(matrix.items())]}


def verify_changes(audit, root, summary, calculated, extension):
    expected = {"candidata_anterior": summary["candidata"], "cambios": calculated["cambios"],
                "totales": calculated["totales"], "ampliacion_registro_salidas": extension}
    require(audit.json(root / "cambios.json") == expected, "Reported cambios.json differs from the independently calculated transitions/extension")
    rows = list(csv.reader(io.StringIO(audit.read(root / "cambios.tsv").decode("utf-8")), delimiter="\t"))
    table = [["tipo", "phpt", "anterior", "actual", "bloqueo anterior", "bloqueo actual"]]
    table.extend([row["tipo"], row["phpt"], row["anterior"], row["actual"], " | ".join(row["bloqueo_anterior"]),
                  " | ".join(row["bloqueo_actual"])] for row in calculated["cambios"])
    require(rows == table, "Reported cambios.tsv differs from the independently calculated transitions")


def verify_exit_usage(old, current, previous_summary, current_summary, recorded, extension):
    require(previous_summary["identidad"]["salidas_php_sha256"] == extension["anterior_sha256"]
            and current_summary["identidad"]["salidas_php_sha256"] == extension["actual_sha256"], "PHPT summary does not identify the exact previous/expanded exit registries")
    for name, row in current.items():
        for mode, measured in row.get("modos", {}).items():
            expected = recorded["casos"].get(name, {}).get("exit", old[name]["modos"][mode]["exit_esperado"])
            require(measured["exit_esperado"] == expected, f"PHPT mode used another reference exit contract: {name}/{mode}")


def write_cohort_report(out, cohort, old, current):
    rows = []
    for member in cohort:
        name = member["phpt"]
        before, after = old[name], current[name]
        gain = before["estado"] != "PASS" and after["estado"] == "PASS"
        group = ("desde_pendiente_referencia" if before["estado"] == "PENDIENTE_SALIDA_REFERENCIA" else "desde_otros_estados") if gain else "sin_ganancia"
        rows.append({"group": member["group"], "phpt": name, "sha256": before["sha256"],
                     "anterior": before["estado"], "actual": after["estado"], "modos_anteriores": before.get("modos", {}),
                     "modos_actuales": after.get("modos", {}), "bloqueos_anteriores": blockers(before),
                     "bloqueos_actuales": blockers(after), "clasificacion_ganancia": group})
    write_json(out / "cohort.json", rows)
    table = [["group", "phpt", "sha256", "anterior", "actual", "contiguous_anterior", "contiguous_actual",
              "segmented_anterior", "segmented_actual", "bloqueo_anterior", "bloqueo_actual", "clasificacion_ganancia"]]
    table.extend([row["group"], row["phpt"], row["sha256"], row["anterior"], row["actual"],
                  *[row[key][mode]["estado"] for mode in MODES for key in ("modos_anteriores", "modos_actuales")],
                  " | ".join(row["bloqueos_anteriores"]), " | ".join(row["bloqueos_actuales"]), row["clasificacion_ganancia"]] for row in rows)
    write_tsv(out / "cohort.tsv", table)


def main():
    parser = ArgumentParser(description=__doc__)
    for option in ("baseline", "current", "rust", "previous-exits", "recorded-reference", "cohort", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    out = args.out.resolve()
    if out.exists():
        parser.error("--out must be a new directory")
    inputs = {name: getattr(args, name).resolve() for name in ("baseline", "current", "rust", "previous_exits", "recorded_reference", "cohort")}
    for name in ("baseline", "current", "recorded_reference"):
        root = inputs[name]
        if out == root or root in out.parents or out in root.parents:
            parser.error("--out must not overlap an input evidence tree")
    out.mkdir(parents=True, exist_ok=False)
    audit, calculated, current = Audit(), None, None
    write_json(out / "inputs.json", {"paths": {name: str(path) for name, path in inputs.items()},
                                     "purpose": "Read-only audit of completed evidence; no PHP/Rust execution"})
    try:
        previous = audit.check("load_fixed_r33", lambda: load_run(audit, inputs["baseline"], baseline=True))
        candidate = audit.check("load_current_run", lambda: load_run(audit, inputs["current"]))
        audit.check("baseline_manifest", lambda: verify_manifest(audit, inputs["baseline"], HARNESS_FILES))
        audit.check("current_manifest", lambda: verify_manifest(audit, inputs["current"], HARNESS_FILES))
        require(previous is not None and candidate is not None, "Both complete runs are required for comparison")
        old_summary, old = previous
        new_summary, current = candidate
        audit.check("baseline_consistency", lambda: validate_run(old_summary, old, baseline=True))
        audit.check("current_consistency", lambda: validate_run(new_summary, current))
        audit.check("baseline_case_and_blocker_tables", lambda: verify_run_tables(audit, inputs["baseline"], old))
        audit.check("current_case_and_blocker_tables", lambda: verify_run_tables(audit, inputs["current"], current))
        audit.check("fixed_identity_and_case_contracts", lambda: compare_identity(old_summary, new_summary, old, current))
        audit.check("current_cli_hash", lambda: require(audit.file_hash(inputs["rust"], 512 * 1024 * 1024)
                    == new_summary["identidad"]["rust_sha256"], "Current PHPT evidence belongs to another Rust CLI"))
        cohort = audit.check("fixed_100_case_cohort", lambda: load_cohort(audit, inputs["cohort"], old))
        calculated = audit.check("independent_transitions", lambda: transitions(old, current))
        if calculated is not None:
            write_json(out / "transitions.json", calculated)
            write_tsv(out / "transitions.tsv", [["tipo", "phpt", "anterior", "actual", "bloqueo_anterior", "bloqueo_actual"],
                      *[[row["tipo"], row["phpt"], row["anterior"], row["actual"], " | ".join(row["bloqueo_anterior"]),
                         " | ".join(row["bloqueo_actual"])] for row in calculated["cambios"]]])
            audit.check("no_parent_pass_lost_in_either_mode", lambda: require(not calculated["perdidas"] and not calculated["perdidas_por_modo"], "A previous PASS was lost globally or in an individual mode"))
        if cohort is not None:
            cohort_data, members = cohort
            audit.check("cohort_report", lambda: write_cohort_report(out, members, old, current))
            recording = audit.check("official_reference_recording_and_additive_contracts", lambda: check_recording(
                audit, inputs["recorded_reference"], inputs["previous_exits"], cohort_data, members, old))
            if recording is not None:
                recorded, extension = recording
                write_json(out / "reference-extension.json", extension)
                audit.check("exact_exit_registry_used", lambda: verify_exit_usage(old, current, old_summary, new_summary, recorded, extension))
                if calculated is not None:
                    audit.check("reported_changes_match_jsonl", lambda: verify_changes(audit, inputs["current"], old_summary, calculated, extension))
        audit.check("inputs_unchanged_after_audit", audit.unchanged)
    except Exception as error:
        audit.checks.append({"check": "audit_completion", "status": "FAIL", "error": str(error)})
    finally:
        failed = [entry for entry in audit.checks if entry["status"] != "PASS"]
        status = {"status": "FAIL" if failed else "PASS", "checks": len(audit.checks), "failed_checks": len(failed),
                  "expected_catalog_cases": 5050, "expected_reference_passed": 4920, "expected_executed_cases": 4610,
                  "expected_baseline_pass": 602, "expected_cohort_cases": 100, "comparison_available": calculated is not None,
                  "minimum_new_passes_required": None,
                  "note": "PHPT integrity/non-regression gate only; no claim of complete PHP compatibility or performance approval."}
        if calculated is not None:
            status.update({"current_pass": sum(row["estado"] == "PASS" for row in current.values()),
                           "gained": len(calculated["ganadas"]), "lost": len(calculated["perdidas"]),
                           "lost_modes": len(calculated["perdidas_por_modo"]),
                           "gained_from_pending_reference": len(calculated["ganadas_desde_pendiente_referencia"]),
                           "gained_from_other_states": len(calculated["ganadas_desde_otros_estados"])})
        write_json(out / "checks.json", audit.checks)
        write_json(out / "status.json", status)
        write_json(out / "input-hashes.json", {str(path): value for path, (value, _) in sorted(audit.snapshots.items())})
        files = sorted(path for path in out.iterdir() if path.is_file())
        (out / "MANIFEST.sha256").write_text("".join(f"{digest(path.read_bytes())}  {path.name}\n" for path in files), encoding="utf-8")
    print("R35_PHPT_GATE:", status["status"])
    if calculated is not None:
        print(f"PHPT: {status['current_pass']}/4920; gained={status['gained']}; lost={status['lost']}; lost_modes={status['lost_modes']}")
        print(f"GAIN_ORIGINS: pending_reference={status['gained_from_pending_reference']}; other_states={status['gained_from_other_states']}")
    print("CHECKS:", status["checks"], "FAILED:", status["failed_checks"])
    for failure in failed:
        print("FAIL:", failure["check"], failure["error"], file=sys.stderr)
    print("REPORT:", out)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    raise SystemExit(main())
