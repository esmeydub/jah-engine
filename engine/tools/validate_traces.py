"""Compare exception text, traceback and exit status byte for byte."""

import json
from pathlib import Path
import re
import subprocess
import sys

CASES = (
    "add_004.phpt", "add_007.phpt", "div_002.phpt", "mul_001.phpt", "sub_001.phpt",
    "mod_001.phpt", "xor_001.phpt", "pow_array_leak.phpt", "assign_op_type_error.phpt",
    "bug33318.phpt", "bug70944.phpt", "exception_001.phpt", "exception_003.phpt",
    "exception_004.phpt", "exception_006.phpt", "exception_007.phpt", "exception_015.phpt", "gh8810_1.phpt",
    "match/006.phpt", "match/007.phpt", "match/037.phpt", "match/match_of_phi_optimization.phpt",
    "throw_reference.phpt", "throwable_001.phpt", "throwable_002.phpt", "try/try_finally_001.phpt",
    "try/try_finally_003.phpt", "try/try_finally_024.phpt", "try/try_finally_025.phpt",
    "try/try_finally_026.phpt", "try/try_finally_027.phpt", "try/try_finally_recursive_previous.phpt",
)

EXTRA = {
    "division.php": b"<?php\necho 7;\necho 1 /\n0;",
    "bytes.php": br"""<?php
class Reader {
    public function check($x) { return 7 / $x; }
}
function run($long, $bool, $nil, $list, $obj, $float) {
    try { $obj->check(0); }
    catch (Throwable $e) { throw new Exception("a\0b", 42, $e); }
}
$reader = new Reader();
try { run("abcdefghijklmnopq'\0\xC3\xA9", false, null, [3], $reader, 2.5); }
catch (Throwable $e) { echo (string)$e, "\n"; throw $e; }
""",
    "trace-methods.php": br"""<?php
function Make(&$x) {
    $x="new";
    return new
        Exception("original");
}
$x="old";
try {
    $e=make(
        $x
    );
    $x="after";
    throw $e;
} catch (Throwable $e) {
    echo $e->getFile(), "|", $e->getLine(), "\n", $e->getTraceAsString(), "\n";
}
try {
    intdiv('8.0', false);
} catch (Throwable $e) { echo $e->__toString(); }
""",
}


def run(command, source):
    result = subprocess.run([*command, str(source)], capture_output=True, check=False, timeout=10)
    return (result.returncode, result.stdout.hex(), result.stderr.hex())


def main():
    output, rust, php, zend = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    oracle = [str(php), "-n", "-d", "display_errors=1", "-d", "log_errors=0",
              "-d", "zend.exception_ignore_args=0", "-d", "zend.exception_string_param_max_len=15"]
    engines = {"contiguous": [str(rust), "--php-fatal"],
               "segmented": [str(rust), "--segmented-arrays", "--php-fatal"]}
    fixtures = dict(EXTRA)
    for name in CASES:
        data = (zend / name).read_bytes().split(b"--FILE--\n", 1)[1]
        fixtures[str(Path(name).with_suffix(".php"))] = re.split(rb"^--EXPECT[A-Z]*--\n", data, maxsplit=1, flags=re.M)[0]
    with (output / "cases.jsonl").open("w") as log:
        for name, content in fixtures.items():
            source = output / name
            source.parent.mkdir(parents=True, exist_ok=True)
            source.write_bytes(content)
            php_result = run(oracle, source)
            rust_results = {mode: run(command, source) for mode, command in engines.items()}
            log.write(json.dumps({"case": name, "php": php_result, "rust": rust_results}) + "\n")
            assert php_result[0] in (0, 255), name
            for mode, result in rust_results.items():
                assert result == php_result, (name, mode, result, php_result)
    print(f"TRACE_DIFFERENTIAL: PASS ({len(fixtures)} programs, both array modes)")


if __name__ == "__main__":
    main()
