"""Compare integer division and pre-fault output against the pinned PHP CLI."""

import json
from pathlib import Path
import random
import subprocess
import sys


def run(command, source):
    return subprocess.run(
        [*command, str(source)], capture_output=True, check=False, timeout=10
    )


def observe(output):
    return {
        "exit": output.returncode,
        "stdout": output.stdout.decode("ascii"),
        "stderr": output.stderr.decode("ascii"),
    }


def main():
    output, rust, php, official = map(Path, sys.argv[1:])
    output.mkdir()
    reference = [str(php), "-n", "-d", "display_errors=stderr", "-d", "log_errors=0"]
    modes = {"contiguous": [str(rust)], "segmented": [str(rust), "--segmented-arrays"]}
    random_values = random.Random(8427)
    pairs = [
        (random_values.randrange(-(2**63), 2**63), sign * random_values.randrange(1, 2**31))
        for _ in range(120)
        for sign in (1, -1)
    ]
    pairs += [(2**63 - 1, n) for n in (1, -1, 2, -2, 3, 2**63 - 1)]
    pairs += [(-(2**63), n) for n in (1, 2, -2, -(2**63), 2**63 - 1)]

    def literal(number):
        return "PHP_INT_MIN" if number == -(2**63) else str(number)

    samples = [
        f"var_dump(intdiv({literal(left)}, {literal(right)}));"
        for left, right in pairs
    ]
    official_body, expected = official.read_text().split("--FILE--\n", 1)[1].split("--EXPECT--\n", 1)
    fixtures = [
        ("official-64bit", official_body, None),
        ("named", """<?php
        function boundary($value=PHP_INT_MAX){return $value;}
        $x=12;
        var_dump(INTDIV($x, $x=3,), $x);
        var_dump(intdiv(num2: $x, num1: $x=12), $x, intdiv(boundary(), 3));
        var_dump(intdiv(' -7e0 ', true), intdiv(7.0, -3), PHP_INT_SIZE);
        """, None),
        ("vectors", "<?php\n" + "\n".join(samples), None),
        ("divide-by-zero", "<?php echo 'prefix'; intdiv(2, false); echo 'unreachable';",
         ("DivisionByZero", "DivisionByZeroError: Division by zero")),
        ("overflow", "<?php function fail(){intdiv(PHP_INT_MIN, -1);} echo 'prefix'; fail(); echo 'unreachable';",
         ("IntegerDivisionOverflow", "ArithmeticError: Division of PHP_INT_MIN by -1 is not an integer")),
    ]
    with (output / "cases.jsonl").open("w") as report:
        for name, script, fault in fixtures:
            path = output / f"{name}.php"
            path.write_text(script)
            php_result = run(reference, path)
            rust_results = {mode: run(command, path) for mode, command in modes.items()}
            report.write(json.dumps({
                "case": name,
                "php": observe(php_result),
                "rust": {mode: observe(result) for mode, result in rust_results.items()},
            }) + "\n")
            if fault is None:
                assert (php_result.returncode, php_result.stderr) == (0, b""), name
                if name == "official-64bit":
                    assert php_result.stdout == expected.encode(), name
            else:
                assert php_result.returncode == 255 and php_result.stdout == b"prefix", name
                assert fault[1].encode() in php_result.stderr, name
            for mode, result in rust_results.items():
                assert result.stdout == php_result.stdout, (name, mode)
                wanted = (0, b"") if fault is None else (1, f"execution error: {fault[0]}\n".encode())
                assert (result.returncode, result.stderr) == wanted, (name, mode)
    print(f"INTEGER_DIVISION_DIFFERENTIAL: PASS ({len(fixtures)} scripts, {len(pairs)} generated pairs, both array modes)")


if __name__ == "__main__":
    main()
