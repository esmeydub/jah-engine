#!/usr/bin/env python3
"""Compare the integrated R32 fixtures with the pinned PHP reference, byte for byte."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

PHP_SHA256 = 'd56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7'

def digest(path):
    with path.open('rb') as stream:
        result = sha256()
        for data in iter(lambda: stream.read(1024 * 1024), b''):
            result.update(data)
        return result.hexdigest()

def run(command):
    try:
        result = subprocess.run(command, capture_output=True, timeout=30, check=False)
        return result.returncode, result.stdout, result.stderr, None
    except subprocess.TimeoutExpired as error:
        return 124, error.stdout or b'', error.stderr or b'', 'TIMEOUT'

def save(path, label, result):
    code, stdout, stderr, error = result
    (path / (label + '.stdout')).write_bytes(stdout)
    (path / (label + '.stderr')).write_bytes(stderr)
    (path / (label + '.exit')).write_text(str(code) + '\n')
    if error:
        (path / (label + '.error')).write_text(error + '\n')

def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('--rust', type=Path, required=True)
    parser.add_argument('--php', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    binary, reference = args.rust.resolve(strict=True), args.php.resolve(strict=True)
    out = args.out.resolve()
    if out.exists():
        parser.error('--out must be a new directory')
    initial = {str(binary): digest(binary), str(reference): digest(reference)}
    if initial[str(reference)] != PHP_SHA256:
        raise ValueError('The PHP reference hash changed')
    fixtures = Path(__file__).resolve().parent.parent / 'fixtures/r32'
    cases = json.loads((fixtures / 'cases.json').read_text())
    if len(cases) != 44 or len({c['name'] for c in cases}) != 44:
        raise ValueError('The integrated R32 differential set must contain 44 fixtures')
    snapshot = {str(path): digest(path) for path in fixtures.iterdir() if path.is_file()}
    out.mkdir(parents=True, exist_ok=False)
    (out / 'binaries.json').write_text(json.dumps(initial, indent=2) + '\n')
    rows, failed = [], 0
    try:
        for case in cases:
            name = case['name']
            if not name.replace('_', '').isalnum():
                raise ValueError('Invalid fixture identity')
            source = fixtures / (name + '.php')
            case_out = out / name
            case_out.mkdir()
            official = run([str(reference), '-n', '-d', 'display_errors=1', '-d',
                            'error_reporting=32767', '-d', 'log_errors=0', str(source)])
            save(case_out, 'php', official)
            oracle_ok = official[3] is None and official[0] == case['exit'] and official[2] == b''
            if case['kind'] == 'positive':
                oracle_ok = oracle_ok and official[1] == (fixtures / (name + '.expected')).read_bytes()
            elif case['kind'] == 'declaration_error':
                message = (fixtures / (name + '.diagnostic')).read_bytes()
                oracle_ok = oracle_ok and (b'Fatal error: ' + message + b' in ') in official[1]
            else:
                raise ValueError('Unknown fixture kind')
            for mode in ('contiguous', 'segmented'):
                flags = ['--php-fatal', '-d', 'display_errors=1', '-d', 'error_reporting=32767']
                if mode == 'segmented':
                    flags.append('--segmented-arrays')
                actual = run([str(binary), *flags, str(source)])
                save(case_out, mode, actual)
                passed = oracle_ok and actual[3] is None and actual[:3] == official[:3]
                failed += not passed
                row = {'case': name, 'mode': mode, 'kind': case['kind'],
                       'php_exit': official[0], 'rust_exit': actual[0],
                       'oracle_matches_fixture': oracle_ok, 'result': 'PASS' if passed else 'FAIL'}
                rows.append(row)
                print('\t'.join(str(row[k]) for k in ('case', 'mode', 'php_exit', 'rust_exit', 'result')), flush=True)
        for path, expected in initial.items():
            if digest(Path(path)) != expected:
                raise ValueError('A binary changed during differential validation')
        for path, expected in snapshot.items():
            if digest(Path(path)) != expected:
                raise ValueError('A fixture changed during differential validation')
    finally:
        (out / 'results.json').write_text(json.dumps(rows, indent=2) + '\n')
        files = sorted(path for path in out.rglob('*') if path.is_file())
        (out / 'MANIFEST.sha256').write_text(''.join(digest(path) + '  ' + path.relative_to(out).as_posix() + '\n' for path in files))
    print('DIFFERENTIAL_TOTAL:', len(rows))
    print('DIFFERENTIAL_FAILURES:', failed)
    if failed or len(rows) != 88:
        raise ValueError('R32 exact differential gate failed')

if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print('R32_DIFFERENTIAL_ERROR:', error, file=sys.stderr)
        raise SystemExit(1)
