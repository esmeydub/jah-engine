#!/usr/bin/env python3
"""Compare the fixed R36 callable and method introspection fixtures with the pinned PHP reference."""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys

PHP_SHA256 = 'd56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7'
FIXTURE_COUNT = 2
COMPARISON_COUNT = FIXTURE_COUNT * 2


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


def snapshot(directory):
    files = sorted(directory.iterdir())
    if any(path.is_symlink() or not path.is_file() for path in files):
        raise ValueError('Fixture directory must contain regular files only')
    return {path.name: digest(path) for path in files}


def load_cases(fixtures):
    cases = json.loads((fixtures / 'cases.json').read_text())
    if not isinstance(cases, list) or len(cases) != FIXTURE_COUNT:
        raise ValueError('R36 differential set must contain exactly 2 fixtures')
    names = set()
    expected_files = {'cases.json', 'cohort.tsv'}
    for case in cases:
        if set(case) != {'name', 'kind', 'exit'}:
            raise ValueError('Unexpected fixture contract fields')
        name, kind = case['name'], case['kind']
        if not isinstance(name, str) or re.fullmatch(r'[a-z][a-z0-9_]*', name) is None or name in names:
            raise ValueError('Invalid or repeated fixture identity')
        names.add(name)
        if type(case['exit']) is not int or not (
                kind == 'positive' and case['exit'] == 0
                or kind == 'diagnostic_output' and case['exit'] in (0, 255)):
            raise ValueError('Invalid fixture kind or expected exit')
        expected_files.update((name + '.php', name + '.expected'))
    if set(snapshot(fixtures)) != expected_files:
        raise ValueError('Fixture file set differs from cases.json and cohort.tsv')
    return cases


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
        raise ValueError('The pinned PHP reference hash changed')
    fixtures = Path(__file__).resolve().parent.parent / 'fixtures/r36'
    if out == fixtures or fixtures in out.parents or out in fixtures.parents:
        parser.error('--out must not overlap the fixture tree')
    cases = load_cases(fixtures)
    before = snapshot(fixtures)
    out.mkdir(parents=True, exist_ok=False)
    (out / 'binaries.json').write_text(json.dumps(initial, indent=2) + '\n')
    (out / 'fixtures.json').write_text(json.dumps(before, indent=2, sort_keys=True) + '\n')
    (out / 'cases.json').write_bytes((fixtures / 'cases.json').read_bytes())
    rows, failed = [], 0
    status = {'status': 'FAIL', 'fixture_count': FIXTURE_COUNT,
              'expected_comparisons': COMPARISON_COUNT, 'inputs_preserved': False}
    try:
        for case in cases:
            name = case['name']
            source = fixtures / (name + '.php')
            case_out = out / name
            case_out.mkdir()
            expected = (fixtures / (name + '.expected')).read_bytes()
            if case['kind'] == 'diagnostic_output':
                expected = expected.replace(b'{{FILE}}', os.fsencode(source.resolve(strict=True)))
            (case_out / 'expected.stdout').write_bytes(expected)
            (case_out / 'expected.exit').write_text(str(case['exit']) + '\n', encoding='ascii')
            official = run([str(reference), '-n', '-d', 'display_errors=1', '-d',
                            'error_reporting=32767', '-d', 'log_errors=0', str(source)])
            save(case_out, 'php', official)
            oracle_ok = official[3] is None and official[0] == case['exit'] and official[2] == b''
            oracle_ok = oracle_ok and official[1] == expected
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
        if any(digest(Path(path)) != expected for path, expected in initial.items()):
            raise ValueError('A binary changed during differential validation')
        if snapshot(fixtures) != before:
            raise ValueError('Fixture contents or file set changed during differential validation')
        status['inputs_preserved'] = True
        if failed or len(rows) != COMPARISON_COUNT:
            raise ValueError('R36 exact differential gate failed')
        status['status'] = 'PASS'
    except BaseException as error:
        status['error'] = str(error)
        raise
    finally:
        status.update(comparisons=len(rows), failures=failed)
        (out / 'results.json').write_text(json.dumps(rows, indent=2) + '\n')
        (out / 'status.json').write_text(json.dumps(status, indent=2, sort_keys=True) + '\n')
        files = sorted(path for path in out.rglob('*') if path.is_file())
        (out / 'MANIFEST.sha256').write_text(''.join(digest(path) + '  ' + path.relative_to(out).as_posix() + '\n' for path in files))
        print('DIFFERENTIAL_TOTAL:', len(rows))
        print('DIFFERENTIAL_FAILURES:', failed)


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print('R36_DIFFERENTIAL_ERROR:', error, file=sys.stderr)
        raise SystemExit(1)
