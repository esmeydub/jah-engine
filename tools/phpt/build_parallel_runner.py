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
    parser.add_argument("--extended-ini", action="store_true")
    parser.add_argument("--architecture-skipif", action="store_true")
    parser.add_argument("--readonly-skipif", action="store_true")
    args = parser.parse_args()
    if args.extended_ini and not args.enable_ini:
        parser.error("--extended-ini requiere --enable-ini")''')
replace_once("        for relative, reference_status in sorted(catalog.items()):",
             '''        pending = []
        for ordinal, (relative, reference_status) in enumerate(sorted(catalog.items())):''')
replace_once('''                source = scratch / PurePosixPath(relative).with_suffix(".php")
                row.update(measure_case(binary, php, matcher, source, sections, (exit_contract or {}).get("exit"), args.php_fatal, configured or ()))''',
             '''                source = scratch / str(ordinal) / "Zend" / "tests" / PurePosixPath(relative).with_suffix(".php")
                arguments = (binary, php, matcher, source, sections,
                             (exit_contract or {}).get("exit"), args.php_fatal, configured or ())
                if extended or portability:
                    reference = scratch / f"{ordinal}-reference" / "Zend" / "tests" / PurePosixPath(relative).with_suffix(".php")
                    measure = measure_architecture_skipif if portability else measure_supported_ini
                    pending.append((row, (*arguments, reference), measure))
                else:
                    pending.append((row, arguments, measure_case))''')
replace_once('''            rows.append(row)
    if digest(binary.read_bytes())''',
             '''            rows.append(row)
        def execute(case):
            _, arguments, measure = case
            return measure(*arguments)
        with ThreadPoolExecutor(max_workers=args.jobs) as executor:
            for (row, _, _), result in zip(pending, executor.map(execute, pending)):
                row.update(result)
                if row["estado"] == "PENDIENTE_ARNES":
                    row.pop("ini", None)
    if digest(binary.read_bytes())''')
replace_once('def write_json(path, value):',
             Path(__file__).with_name('ini_profile.py').read_text() + '\n\n'
             + Path(__file__).with_name('portability_profile.py').read_text() + '\n\ndef write_json(path, value):')
replace_once('''            state, requirements = eligibility(reference_status, set(sections), configured is not None)''',
             '''            extended = False
            if args.extended_ini and configured is None and "INI" in sections:
                configured = supported_ini_flags(sections["INI"])
                extended = configured is not None
            skipif = sections.get("SKIPIF")
            portability = skipif is not None and (
                args.architecture_skipif and supports_architecture_skipif(skipif)
                or args.readonly_skipif and supports_readonly_probes(skipif)
            )
            admitted = set(sections) - ({"SKIPIF"} if portability else set())
            state, requirements = eligibility(reference_status, admitted, configured is not None)''')
replace_once('''    identity["salidas_php_sha256"], exit_contracts''',
             '''    if args.extended_ini:
        identity["perfil_ini_ampliado"] = sorted(EXTENDED_INI_VALUES)
    if args.readonly_skipif:
        identity["perfil_skipif"] = "read-only-probes"
    elif args.architecture_skipif:
        identity["perfil_skipif"] = "architecture-literal"
    identity["salidas_php_sha256"], exit_contracts''')
output = Path(destination)
with output.open("x") as stream:
    stream.write(runner)
