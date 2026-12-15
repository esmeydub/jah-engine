"""Compare the effects of finally and its pending exits with PHP."""

import json
from pathlib import Path
import subprocess
import sys

OFFICIAL = (
    "bug66608.phpt", "bug70012.phpt", "bug72215.phpt",
    "exception_set_previous_leak.phpt", "temporary_cleaning_010.phpt",
    "try/bug70228_2.phpt", "try/bug70228_3.phpt", "try/bug70228_4.phpt",
    "try/bug72213.phpt", "try/catch_finally_001.phpt", "try/catch_finally_002.phpt",
    "try/catch_finally_004.phpt", "try/try_catch_finally_004.phpt",
    "try/try_catch_finally_005.phpt", "try/try_finally_002.phpt",
    "try/try_finally_010.phpt", "try/try_finally_013.phpt", "try/try_finally_014.phpt",
    "try/try_finally_015.phpt", "try/try_finally_021.phpt",
)


def observe(command, source):
    run = subprocess.run([*command, str(source)], capture_output=True, check=False, timeout=10)
    return (run.returncode, run.stdout.decode("ascii"), run.stderr.decode("ascii"))


def main():
    output, rust, php, zend = map(Path, sys.argv[1:])
    output.mkdir()
    oracle = [str(php), "-n", "-d", "display_errors=stderr", "-d", "log_errors=0"]
    engines = {"contiguous": [str(rust)], "segmented": [str(rust), "--segmented-arrays"]}
    fixtures = []
    for name in OFFICIAL:
        source, expected = (zend / name).read_bytes().split(b"--FILE--\n", 1)[1].split(b"--EXPECT--\n", 1)
        fixtures.append((name, source, expected.decode("ascii"), False))
    fixtures += [
        ("cancelled-break", b"""<?php
            foreach ([1,2] as $o) {foreach ([3,4] as $i) {
                try {try {break 2;} finally {throw new Exception;}} catch (Exception) {}
                echo $o,$i,":";
            }}
        """, "13:14:23:24:", False),
        ("terminal-exception", b"""<?php
            try {try {echo "1";throw new Exception("fail");} finally {echo "2";}}
            finally {echo "3";}
        """, "123", True),
    ]
    with (output / "cases.jsonl").open("w") as log:
        for index, (name, source, expected, fatal) in enumerate(fixtures):
            path = output / f"{index:02}.php"
            path.write_bytes(source)
            php_result = observe(oracle, path)
            rust_results = {mode: observe(command, path) for mode, command in engines.items()}
            log.write(json.dumps({"case": name, "php": php_result, "rust": rust_results}) + "\n")
            if fatal:
                assert php_result[:2] == (255, expected) and "Uncaught Exception: fail" in php_result[2], name
                for mode, result in rust_results.items():
                    assert result == (1, expected, "execution error: UncaughtThrown(Exception)\n"), (name, mode, result)
            else:
                assert php_result == (0, expected, ""), (name, php_result)
                for mode, result in rust_results.items():
                    assert result == php_result, (name, mode, result, php_result)
    print(f"FINALLY_DIFFERENTIAL: PASS ({len(fixtures)} programs, both array modes)")


if __name__ == "__main__":
    main()
