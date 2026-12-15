#!/usr/bin/env python3
"""C01-B05-R1. Run exclusively in C04's central validation.
Usage: validate_user_classes.py OUT RUST_CLI PHP_8_4_27 FIXTURES
Expected output is hex (including binary strings), not executed by C01.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

out, rust, php, fixtures = (Path(x).resolve() for x in sys.argv[1:5])
out.mkdir(parents=True, exist_ok=False)
work = out / 'sources'
work.mkdir()
fixture = fixtures / 'c01_user_class_cases.json'
wrapper = fixtures / 'array_source_reference.php'
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
identity = {str(p): sha(p) for p in (rust, php, fixture, wrapper)}
(out / 'identity.json').write_text(json.dumps(identity, indent=2)+'\n')
cases = json.loads(fixture.read_text())
assert sha(php) == 'd56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7', 'incorrect PHP reference'
counts = dict(php=0, positive=0, negative=0, runtime=0, boundary_php=0, boundary=0)
planned = 3*len(cases['positive']) + 2*(len(cases['negative'])+len(cases['runtime'])) + 5

def log(row):
    with (out/'raw.jsonl').open('a') as f:
        f.write(json.dumps(row)+'\n')
        f.flush()

def run(cmd, name, mode, expected, family):
    row = dict(case=name, mode=mode, family=family, expected=expected, command=[str(x) for x in cmd], valid=False)
    try:
        p = subprocess.run(row['command'], capture_output=True, timeout=90)
    except subprocess.TimeoutExpired as e:
        log(dict(row, status='TIMEOUT', stdout=(e.stdout or b'').hex(), stderr=(e.stderr or b'').hex()))
        raise
    except OSError as e:
        log(dict(row, status='OS_ERROR', error=str(e)))
        raise
    row.update(exit=p.returncode, stdout=p.stdout.hex(), stderr=p.stderr.hex())
    row['valid'] = (row['exit'] == expected['exit'] and row['stdout'] == expected['stdout'] and
                    (p.stderr.startswith(b'compile error') if expected.get('compile_error') else row['stderr']==expected['stderr']))
    log(row)
    if not row['valid']:
        raise RuntimeError((name, mode, p.returncode, p.stdout, p.stderr, expected))

def source(name, body):
    p = work/(name+'.php')
    p.write_bytes(('<?php '+body+'\n').encode('utf-8'))
    return p

def success(want):
    bytes.fromhex(want)
    return dict(exit=0, stdout=want, stderr=b'integer:1\n'.hex())

def reject(marker):
    if marker=='compile error':
        return dict(exit=1, stdout='', compile_error=True)
    return dict(exit=1, stdout='', stderr=('execution error: '+marker+'\n').encode().hex())

def native(p, mode):
    return [rust, '--inspect-return'] + (['--segmented-arrays'] if mode=='segmented' else []) + [p]

def official(p):
    return [php, '-n', '-d', 'opcache.enable=0', '-d', 'opcache.enable_cli=0', '-d', 'error_reporting=-1', wrapper, p]

modes = ('contiguous', 'segmented')
status = 'FAIL_OR_INCOMPLETE'
try:
    for name, (body, want) in cases['positive'].items():
        p=source(name,body); expected=success(want)
        run(official(p),name,'php',expected,'positive'); counts['php']+=1
        for mode in modes:
            run(native(p,mode),name,mode,expected,'positive'); counts['positive']+=1
    for family in ('negative','runtime'):
        for name, entry in cases[family].items():
            body, marker = (entry,'compile error') if family=='negative' else entry
            p=source(family+'-'+name,body)
            for mode in modes:
                run(native(p,mode),name,mode,reject(marker),family); counts[family]+=1
    for kind,(body,want) in cases['boundaries'].items():
        p=source('boundary-'+kind,body)
        expected=success(want) if kind=='inside' else reject(want)
        if kind=='inside':
            run(official(p),kind,'php',expected,'boundary'); counts['boundary_php']+=1
        for mode in modes:
            run(native(p,mode),kind,mode,expected,'boundary'); counts['boundary']+=1
    assert sum(counts.values())==planned
    assert identity=={str(p): sha(p) for p in (rust,php,fixture,wrapper)}, 'identity changed'
    status='PASS'
finally:
    (out/'summary.json').write_text(json.dumps(dict(status=status,planned=planned,valid=sum(counts.values()),counts=counts,identity_before=identity,identity_after={str(p):sha(p) for p in (rust,php,fixture,wrapper)}),indent=2)+'\n')
print('USER_CLASS_SOURCE_DIFFERENTIAL: PASS',counts,flush=True)
