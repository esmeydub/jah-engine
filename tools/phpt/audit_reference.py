"""Verify new PASS results against official PHP with the same staged paths."""
import hashlib
import json
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory

adapter, lab, previous, current, destination = (Path(arg).resolve() for arg in sys.argv[1:])
api = runpy.run_path(str(adapter))
upstream = lab / "upstream/php-8.4.27"
php = lab / "build/reference/php-8.4.27/sapi/cli/php"
digest = lambda raw: hashlib.sha256(raw).hexdigest()
assert digest(php.read_bytes()) == api["PHP_SHA256"]
matcher = api["load_matcher"](upstream / "run-tests.php")

def load(report):
    with (report / "casos.jsonl").open() as source:
        return {row["phpt"]: row for row in map(json.loads, source)}

before, after = load(previous), load(current)
assert before.keys() == after.keys()
added = [name for name in after if after[name]["estado"] == "PASS" and before[name]["estado"] != "PASS"]
with TemporaryDirectory(prefix="r106-reference-paths-") as temporary:
    output = {}
    for ordinal, name in enumerate(added):
        row = after[name]
        raw = (upstream / "Zend/tests" / name).read_bytes()
        assert digest(raw) == row["sha256"] == before[name]["sha256"]
        sections = api["parse_sections"](raw)
        assert set(sections) <= api["METADATA"] | api["EXPECTATIONS"] | {"FILE", "FILEEOF", "INI"}
        source = sections.get("FILE")
        if source is None:
            source = sections["FILEEOF"].rstrip(b"\r\n")
        script = Path(temporary) / str(ordinal) / "Zend" / "tests" / Path(name).with_suffix(".php")
        script.parent.mkdir(parents=True)
        script.write_bytes(source)
        ini = api["ini_flags"](sections.get("INI", b""))
        assert ini is not None
        profile = [
            "-n", "-d", "display_errors=1", "-d", "error_reporting=32767", "-d", "log_errors=0",
            "-d", f"open_basedir={script.parent}", "-d", "allow_url_fopen=0",
            "-d", "memory_limit=32M", "-d", "max_execution_time=3", "-d",
            "disable_functions=exec,shell_exec,popen,proc_open,system,passthru,file_put_contents,unlink,rename,copy,fsockopen,stream_socket_client",
        ]
        code, stdout, stderr = api["run_mode"](php, [*profile, *ini], script)
        kind, = api["EXPECTATIONS"] & sections.keys()
        normalize = api["normalize"]
        expected = normalize(sections[kind])
        matches, = api["official_matcher"](php, matcher, expected, kind, [normalize(stdout + stderr)])
        assert matches and not stderr, (name, code, stdout, stderr)
        assert all(mode["exit"] == code for mode in row["modos"].values())
        output[name] = dict(php_exit=code, expectation_sha256=digest(expected), stdout_sha256=digest(stdout))
    assert output
    with destination.open("x") as stream:
        json.dump(output, stream, indent=2)
        stream.write("\n")
print(f"{len(output)} new cases reproduced with official PHP")
