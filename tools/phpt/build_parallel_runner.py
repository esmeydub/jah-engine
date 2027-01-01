"""Build an isolated, bounded execution variant of the pinned PHPT harness."""
import hashlib
import sys
from pathlib import Path

filename, digest, destination = sys.argv[1:]
source = Path(filename).read_bytes()
if hashlib.sha256(source).hexdigest() != digest:
    raise ValueError("El arnés de referencia cambió")
runner = source.decode("utf-8")

def replace_once(old, new):
    global runner
    if runner.count(old) != 1:
        raise ValueError(f"No se encontró un punto de integración único: {old!r}")
    runner = runner.replace(old, new, 1)

replace_once("from tempfile import TemporaryDirectory",
             "from tempfile import TemporaryDirectory\nfrom concurrent.futures import ThreadPoolExecutor")
replace_once('    args = parser.parse_args()',
             '''    parser.add_argument("--jobs", type=int, choices=range(1, 17), default=1)
    args = parser.parse_args()''')
replace_once("        for relative, reference_status in sorted(catalog.items()):",
             '''        pending = []
        for ordinal, (relative, reference_status) in enumerate(sorted(catalog.items())):''')
replace_once('''                source = scratch / PurePosixPath(relative).with_suffix(".php")
                row.update(measure_case(binary, php, matcher, source, sections, (exit_contract or {}).get("exit"), args.php_fatal, configured or ()))''',
             '''                source = scratch / str(ordinal) / "Zend" / "tests" / PurePosixPath(relative).with_suffix(".php")
                pending.append((row, (binary, php, matcher, source, sections,
                                      (exit_contract or {}).get("exit"), args.php_fatal, configured or ())))''')
replace_once('''            rows.append(row)
    if digest(binary.read_bytes())''',
             '''            rows.append(row)
        def execute(case):
            _, arguments = case
            return measure_case(*arguments)
        with ThreadPoolExecutor(max_workers=args.jobs) as executor:
            for (row, _), result in zip(pending, executor.map(execute, pending)):
                row.update(result)
    if digest(binary.read_bytes())''')
output = Path(destination)
with output.open("x") as stream:
    stream.write(runner)
