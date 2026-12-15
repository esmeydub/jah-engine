#!/usr/bin/env python3
"""C01-B04-R1 written differential contract. C04 executes centrally.
All cases and expected bytes are frozen in fixtures; no PHP or Rust run during delivery.
"""
import hashlib,json,subprocess,sys
from pathlib import Path
out,rust,php,fixtures=(Path(s).resolve() for s in sys.argv[1:5])
out.mkdir(parents=True,exist_ok=False)
work=out/'sources';work.mkdir()
fixture=fixtures/'c01_foreach_coexistence_cases.json'
cases=json.loads(fixture.read_text())
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
if sha(php)!='d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7':raise RuntimeError('incorrect PHP reference')
(out/'identity.json').write_text(json.dumps(dict(php=sha(php),rust=sha(rust),fixtures=sha(fixture)),indent=2)+'\n')
counts=dict(php=0,positive=0,negative=0,runtime=0,boundary=0,boundary_php=0)
def log(row):
    with (out/'raw.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
def run(cmd,name,mode,expected):
    try:p=subprocess.run([str(x) for x in cmd],capture_output=True,timeout=90)
    except subprocess.TimeoutExpired as e:
        log(dict(case=name,mode=mode,status='TIMEOUT',stdout=(e.stdout or b'').hex(),stderr=(e.stderr or b'').hex(),expected=expected));raise
    if 'stderr_contains' in expected:
        ok=p.returncode==expected['exit'] and p.stdout.hex()==expected['stdout'] and expected['stderr_contains'].encode() in p.stderr
    else:ok=(p.returncode,p.stdout.hex(),p.stderr.hex())==(expected['exit'],expected['stdout'],expected['stderr'])
    log(dict(case=name,mode=mode,exit=p.returncode,stdout=p.stdout.hex(),stderr=p.stderr.hex(),expected=expected,valid=ok))
    if not ok:raise RuntimeError((name,mode,p.returncode,p.stdout,p.stderr,expected))
    return p

def source(name,body):
    p=work/(name+'.php');p.write_text('<?php '+body+'\n');return p
modes=('contiguous','segmented')
def native(p,mode):return [rust,'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[p]
def official(p):return [php,'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0','-d','error_reporting=-1',fixtures/'array_source_reference.php',p]
def success(want):return dict(exit=0,stdout=want.encode().hex(),stderr=b'integer:1\n'.hex())
def reject(marker):return dict(exit=1,stdout='',stderr_contains=marker)
try:
    for name,(body,want) in cases['positive'].items():
        p=source(name,body);expected=success(want)
        a=run(official(p),name,'php',expected);counts['php']+=1
        for mode in modes:
            run(native(p,mode),name,mode,expected);counts['positive']+=1
    for family in ('negative','runtime'):
        for name,entry in cases[family].items():
            body,marker=(entry,'compile error') if family=='negative' else entry
            p=source(family+'-'+name,body)
            for mode in modes:run(native(p,mode),name,mode,reject(marker));counts[family]+=1
    for mode,entries in cases['mode_boundaries'].items():
        for kind,(body,expected) in entries.items():
            name=f'boundary-{mode}-{kind}';p=source(name,body)
            # PHP has no experimental element-work ceiling. The positive edge
            # has an exact oracle; the first outside edge is a Rust rejection.
            if kind=='inside':run(official(p),name,'php',success(expected));counts['boundary_php']+=1
            run(native(p,mode),name,mode,success(expected) if kind=='inside' else reject(expected));counts['boundary']+=1
except Exception:
    (out/'summary.json').write_text(json.dumps(dict(status='FAIL_OR_INCOMPLETE',**counts),indent=2)+'\n');raise
(out/'summary.json').write_text(json.dumps(dict(status='PASS',**counts),indent=2)+'\n')
print('FOREACH_COEXISTENCE_SOURCE_DIFFERENTIAL: PASS',counts,flush=True)
