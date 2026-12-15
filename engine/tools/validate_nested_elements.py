#!/usr/bin/env python3
"""C01-B02-R1: written differential contract; execute only under C04."""
import hashlib,json,subprocess,sys
from pathlib import Path
out,rust,php,fixtures=(Path(s).resolve() for s in sys.argv[1:5])
out.mkdir(parents=True,exist_ok=False)
work=out/'sources';work.mkdir()
fixtures_file=fixtures/'c01_nested_cases.json'
cases=json.loads(fixtures_file.read_text())
expected_php='d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
if sha(php)!=expected_php:raise RuntimeError('incorrect PHP reference')
(out/'identity.json').write_text(json.dumps({'php':sha(php),'rust':sha(rust),'fixtures':sha(fixtures_file)},indent=2)+'\n')
def log(row):
    with (out/'raw.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
def run(cmd,case,mode,expected):
    try:
        p=subprocess.run([str(x) for x in cmd],capture_output=True,timeout=60)
    except subprocess.TimeoutExpired as e:
        log(dict(case=case,mode=mode,status='TIMEOUT',stdout=(e.stdout or b'').hex(),stderr=(e.stderr or b'').hex(),expected=expected))
        raise
    row=dict(case=case,mode=mode,exit=p.returncode,stdout=p.stdout.hex(),stderr=p.stderr.hex(),expected=expected)
    log(row)
    return p
def source(name,body):
    p=work/(name+'.php');p.write_text('<?php '+body+'\n');return p
modes=('contiguous','segmented')
def native(p,mode):return [rust,'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[p]
counts=dict(positive=0,negative=0,runtime=0,php=0)
for name,(body,want) in cases['positive'].items():
    p=source(name,body);expected=dict(exit=0,stdout=want.encode().hex(),stderr=b'integer:1\n'.hex())
    a=run([php,'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0','-d','error_reporting=-1',fixtures/'array_source_reference.php',p],name,'php',expected)
    if (a.returncode,a.stdout,a.stderr)!=(0,want.encode(),b'integer:1\n'):raise RuntimeError(('oracle mismatch',name))
    counts['php']+=1
    for mode in modes:
        b=run(native(p,mode),name,mode,expected)
        if (b.returncode,b.stdout,b.stderr)!=(a.returncode,a.stdout,a.stderr):raise RuntimeError((name,mode))
        counts['positive']+=1
for family in ('negative','runtime'):
    for name,entry in cases[family].items():
        body,marker=(entry,'compile error') if family=='negative' else entry
        p=source(family+'-'+name,body);expected=dict(exit=1,stdout='',stderr_contains=marker)
        for mode in modes:
            b=run(native(p,mode),name,mode,expected)
            if b.returncode!=1 or b.stdout or marker.encode() not in b.stderr:raise RuntimeError((name,mode,marker))
            if family=='runtime' and b'compile error' in b.stderr:raise RuntimeError(('runtime case rejected by compiler',name,mode))
            counts[family]+=1
(out/'summary.json').write_text(json.dumps(dict(status='PASS',**counts),indent=2)+'\n')
print('NESTED_ELEMENT_SOURCE_DIFFERENTIAL: PASS',counts,flush=True)
