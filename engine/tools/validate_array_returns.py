#!/usr/bin/env python3
"""C01-B01B: returned table ownership, exact output, both representations."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'array-returns';work.mkdir(parents=True)
cases=json.loads((fixtures/'c01_return_cases.json').read_text())
rows=[]; diagnostics=[]
def run(cmd):
    r=subprocess.run(list(map(str,cmd)),capture_output=True,timeout=30)
    return dict(exit=r.returncode,stdout=r.stdout.hex(),stderr=r.stderr.hex())
def save(name,body):
    p=work/(name+'.php');p.write_text('<?php '+body+'\n');return p.resolve()
def php_run(p):return run([php,'-n','-d','error_reporting=-1',fixtures/'array_source_reference.php',p])
def rust_run(p,mode):return run([rust,'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[p])
def write(name,data): (out/name).write_text(json.dumps(data,indent=2)+'\n')
for name,(body,want) in cases['positive'].items():
    p=save(name,body);a=php_run(p)
    if a!=dict(exit=0,stdout=want.encode().hex(),stderr=b'integer:1\n'.hex()):raise RuntimeError((name,a,want))
    if not oracle:
        for mode in ('contiguous','segmented'):
            b=rust_run(p,mode);row=dict(case=name,mode=mode,php=a,rust=b);rows.append(row);write('array-return-differential.json',rows)
            if a!=b:raise RuntimeError(row)
    print('ARRAY_RETURN_ORACLE' if oracle else 'ARRAY_RETURN_DIFFERENTIAL',name,'PASS',flush=True)
if not oracle:
    for name,body in cases['negative'].items():
        p=save('reject-'+name,body)
        for mode in ('contiguous','segmented'):
            b=rust_run(p,mode);row=dict(case=name,mode=mode,rust=b);rows.append(row);write('array-return-differential.json',rows)
            if b['exit']!=1 or b['stdout'] or b'compile error' not in bytes.fromhex(b['stderr']):raise RuntimeError(row)
for name,body in cases['diagnostic'].items():
    p=save('diagnostic-'+name,body);a=php_run(p)
    for mode in (('oracle-only',) if oracle else ('contiguous','segmented')):
        b=None if oracle else rust_run(p,mode)
        row=dict(case=name,mode=mode,php=a,rust=b,comparison='NOT_RUN' if oracle else ('MATCH' if a==b else 'DIVERGENCE_RECORDED'))
        diagnostics.append(row);write('array-return-diagnostics.json',diagnostics)
        print('ARRAY_RETURN_DIAGNOSTIC',name,mode,row['comparison'],flush=True)
        # Nonzero Rust exit is required for these intentionally unsupported cases.
        if not oracle and b['exit']!=1:raise RuntimeError(row)
print('ARRAY_RETURN_ORACLE_CASES:',len(cases['positive']))
print('ARRAY_RETURN_DIAGNOSTIC_CASES:',len(cases['diagnostic']))
if not oracle:
    print('ARRAY_RETURN_DIFFERENTIAL_EXECUTIONS:',len(cases['positive'])*2)
    print('ARRAY_RETURN_REJECTION_EXECUTIONS:',len(cases['negative'])*2)
    print('ARRAY_RETURN_SOURCE_DIFFERENTIAL: PASS (diagnostic parity pending)')
