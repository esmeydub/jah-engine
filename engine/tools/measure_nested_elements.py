#!/usr/bin/env python3
"""Descriptive only. C04 supplies exact R4 and candidate CLI; no new gates."""
import hashlib,json,random,statistics,subprocess,sys,time
from pathlib import Path
out,old,rust,php=(Path(s).resolve() for s in sys.argv[1:5])
out.mkdir(parents=True,exist_ok=False)
work=out/'sources';work.mkdir()
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
if sha(php)!='d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7':raise RuntimeError('incorrect PHP reference')
protocol=dict(seed=65301,sizes=[64,512,4096],reps=7,clock='process wall monotonic ns including startup',criteria='exact exit/stdout/stderr; descriptive only',php=sha(php),parent_r4=sha(old),candidate=sha(rust))
(out/'protocol.json').write_text(json.dumps(protocol,indent=2)+'\n')
workloads={
 'flat_control':('$a=[1];$r=&$a[0];','$b=$a;$b[0]=$i;unset($b);','echo $a[0];',lambda n:str(n-1),True),
 'ordinary_nested_control':('$a=[[1]];','$b=$a;$b[0][0]=$i;unset($b);','echo $a[0];'.replace('$a[0]','$a[0][0]'),lambda n:'1',True),
 'nested_active':('$a=[[1]];$r=&$a[0][0];','$b=$a;$b[0][0]=$i;unset($b);','echo $a[0][0],":",$r;',lambda n:f'{n-1}:{n-1}',False),
 'nested_singleton':('$a=[[1]];$r=&$a[0][0];unset($r);','$b=$a;$b[0][0]=$i;unset($b);','echo $a[0][0];',lambda n:'1',False),
}
rng=random.Random(protocol['seed']);summary=[]
def log(row):
    with (out/'raw.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
for case,(start,body,end,wanted,comparable) in workloads.items():
    for n in protocol['sizes']:
        p=work/f'{case}-{n}.php';p.write_text(f'<?php {start}for($i=0;$i<{n};$i++){{{body}}}{end}')
        expected=wanted(n).encode();modes=['php','contiguous','segmented']+(['r4-contiguous','r4-segmented'] if comparable else [])
        data={m:[] for m in modes}
        for rep in range(protocol['reps']):
            order=modes.copy();rng.shuffle(order)
            for mode in order:
                args=[php,'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [old if mode.startswith('r4-') else rust]+(['--segmented-arrays'] if mode.endswith('segmented') else [])
                t=time.perf_counter_ns()
                try:r=subprocess.run([str(x) for x in args+[p]],capture_output=True,timeout=60)
                except subprocess.TimeoutExpired as e:
                    log(dict(case=case,n=n,rep=rep,mode=mode,status='TIMEOUT',stdout=(e.stdout or b'').hex(),stderr=(e.stderr or b'').hex(),expected=expected.hex()));raise
                ns=time.perf_counter_ns()-t
                good=r.returncode==0 and r.stdout==expected and not r.stderr
                log(dict(case=case,n=n,rep=rep,mode=mode,ns=ns,exit=r.returncode,stdout=r.stdout.hex(),stderr=r.stderr.hex(),expected=expected.hex(),valid=good))
                if not good:raise RuntimeError((case,n,mode))
                data[mode].append(ns)
        summary.append(dict(case=case,n=n,status='DESCRIPTIVE',median_ns={m:statistics.median(v) for m,v in data.items()},repeatability={m:max(v)/min(v) for m,v in data.items()}))
        (out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print('NESTED_ELEMENT_MEASURE_CAPTURE: COMPLETE (descriptive only)')
