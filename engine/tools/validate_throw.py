"""Compare native throw, constructor arguments and rethrow identity with PHP."""

import json
from pathlib import Path
import subprocess
import sys


def run(command, script):
    result = subprocess.run(
        [*command, str(script)], capture_output=True, check=False, timeout=10
    )
    return result.returncode, result.stdout.hex(), result.stderr.decode("ascii")


def main():
    output, rust, php, zend = map(Path, sys.argv[1:])
    output.mkdir()
    oracle = [str(php), "-n", "-d", "display_errors=stderr", "-d", "log_errors=0"]
    engines = {"contiguous": [str(rust)], "segmented": [str(rust), "--segmented-arrays"]}
    fixtures = [
        ("identity", br"""<?php
            function deeper(&$alias) {
                $alias = 17;
                throw new \Exception("A\0B", 2, new Exception('cause', -1));
            }
            $value = 0;
            $catch = null;
            $bound =& $catch;
            try {
                try { deeper($value); }
                catch (Exception $e) {
                    $saved = $e;
                    throw $e;
                }
            }
            catch (Throwable $catch) {
                var_dump($saved === $catch, $bound === $catch, $value,
                    $catch->getMessage(), $catch->getCode(),
                    $catch->getPrevious()->getMessage(), $catch->getPrevious()->getCode());
            }
        """, None),
        ("precedence", br"""<?php
            $v = null;
            try { throw $v ??= new Exception("assigned"); }
            catch (Exception $e) { echo $e->getMessage(), ':'; }
            try { echo true || throw new Exception('wrong'); echo ':'; }
            catch (Throwable) { echo 'wrong'; }
            try { throw true ? new Exception("ternary") : new Exception("wrong"); }
            catch (Exception $e) { echo $e->getMessage(), ':'; }
            try { throw $v or false; }
            catch (Error $e) { echo $e->getMessage(), ':'; }
            try { var_dump(null ?? throw new Exception("coalesce")); }
            catch (Throwable $e) { echo $e->getMessage(); }
        """, None),
        ("constructors", br"""<?php
            $base = new Exception("old");
            $x = 1;
            try { throw new Error(code: $x, message: $x=3, previous: $base); }
            catch (Exception) { echo 'wrong'; }
            catch (Error $e) {
                var_dump($e->getCode(), $e->getMessage(), $e->getPrevious() === $base);
            }
            try { throw new DivisionByZeroError('custom'); }
            catch (ArithmeticError $e) { echo $e->getMessage(), ':'; }
            try { throw new stdClass(); }
            catch (Error $e) { echo $e->getMessage(); }
        """, None),
        ("uncaught", b"<?php echo 'prefix'; throw new Exception('explicit');",
         ("UncaughtThrown(Exception)", "Uncaught Exception: explicit")),
    ]
    official = {}
    for relative in ("try/catch_novar_1.phpt", "try/bug72629.phpt", "bug38623.phpt",
                     "bug44184.phpt", "bug80046.phpt", "temporary_cleaning_003.phpt",
                     "temporary_cleaning_008.phpt"):
        name = Path(relative).stem
        data = (zend / relative).read_bytes()
        script, expected = data.split(b"--FILE--\n", 1)[1].split(b"--EXPECT--\n", 1)
        fixtures.append((name, script, None))
        official[name] = expected.hex()
    with (output / "cases.jsonl").open("w") as report:
        for name, source, fatal in fixtures:
            script = output / f"{name}.php"
            script.write_bytes(source)
            expected = run(oracle, script)
            results = {mode: run(command, script) for mode, command in engines.items()}
            report.write(json.dumps({"case": name, "php": expected, "rust": results}) + "\n")
            if fatal:
                rust_error, php_error = fatal
                assert expected[0] == 255 and php_error in expected[2], (name, expected)
                for mode, result in results.items():
                    assert result == (1, expected[1], f"execution error: {rust_error}\n"), (name, mode, result)
            else:
                assert expected[0] == 0 and expected[2] == "", (name, expected)
                if name in official:
                    assert expected[1] == official[name], name
                for mode, result in results.items():
                    assert result == expected, (name, mode, result, expected)
    print(f"THROW_DIFFERENTIAL: PASS ({len(fixtures)} programs, both array modes)")


if __name__ == "__main__":
    main()
