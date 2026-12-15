"""Observe source-level catch behavior against the pinned PHP CLI."""

import json
from pathlib import Path
import subprocess
import sys


def run(command, file):
    result = subprocess.run(
        [*command, str(file)], capture_output=True, check=False, timeout=10
    )
    return (result.returncode, result.stdout.decode("ascii"), result.stderr.decode("ascii"))


def main():
    output, rust, php, zend = map(Path, sys.argv[1:])
    output.mkdir()
    reference = [str(php), "-n", "-d", "display_errors=stderr", "-d", "log_errors=0"]
    engines = {"contiguous": [str(rust)], "segmented": [str(rust), "--segmented-arrays"]}
    tests = [
        ("class-order", br"""<?php
        try { echo 'success:'; } catch (Throwable) { echo 'wrong'; }
        try { echo 1/0; }
        catch (Exception) { echo 'wrong'; }
        catch (Unknown|\aRiThMeTiCeRrOr $err) { echo $err->getMessage(), ':'; }
        catch (DivisionByZeroError) { echo 'wrong'; }
        try {
            try {echo 1%0;} catch (Error $err) { echo $err->getMessage(), ':'; echo 1<<-1; }
            catch (Throwable) {echo 'wrong';}
        } catch (Error $err) {echo $err->getMessage();}
        """, None),
        ("unwind", br"""<?php
        function fail(&$x,$n) {
            if ($n>0) { fail($x,$n-1); return 0; }
            $x=19; echo 'callee:'; return intdiv(PHP_INT_MIN,-1);
        }
        $e=null; $alias=&$e; $x=4; $y=7;
        try { $y=fail($x,3); } catch (ArithmeticError $e) {
            echo $alias===$e,':',$x,':',$y,':',$alias->getMessage();
        }
        """, None),
        ("jump-exits", br"""<?php
        function answer() {try {return 42;} catch (Error) {return 0;}}
        $i=0;
        while ($i<4) {
            $i=$i+1;
            try {
                if ($i===1) {continue;}
                if ($i===3) {break;}
                echo 1/0;
            } catch (Error) {echo $i,":";}
        }
        echo $i,":",answer();
        """, None),
        ("uncaught", b"<?php try { echo 'prefix'; echo 1/0; } catch (Exception) { echo 'wrong'; }",
         "DivisionByZeroError: Division by zero"),
    ]
    official = {}
    for name in ("compound_assign_with_numeric_strings", "div_by_zero_compound_refcounted"):
        body = (zend / f"{name}.phpt").read_bytes().split(b"--FILE--\n", 1)[1]
        script, expectation = body.split(b"--EXPECT--\n", 1)
        tests.append((name, script, None))
        official[name] = expectation.decode("ascii")
    with (output / "cases.jsonl").open("w") as log:
        for name, source, fatal in tests:
            file = output / f"{name}.php"
            file.write_bytes(source)
            expected = run(reference, file)
            actual = {mode: run(command, file) for mode, command in engines.items()}
            log.write(json.dumps({"case": name, "php": expected, "rust": actual}) + "\n")
            if fatal:
                assert expected[0] == 255 and fatal in expected[2], name
                for mode, result in actual.items():
                    assert result == (1, expected[1], "execution error: DivisionByZero\n"), (name, mode, result)
            else:
                assert expected[0] == 0 and expected[2] == "", (name, expected)
                if name in official:
                    assert expected[1] == official[name], name
                for mode, result in actual.items():
                    assert result == expected, (name, mode, result, expected)
    print(f"EXCEPTION_DIFFERENTIAL: PASS ({len(tests)} programs, both array modes)")


if __name__ == "__main__":
    main()
