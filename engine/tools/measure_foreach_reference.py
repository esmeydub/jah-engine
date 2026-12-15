#!/usr/bin/env python3
"""Descriptive CLI comparison only, not a gate. Run by C04 after functional PASS."""
import hashlib,json,random,statistics,subprocess,sys,time
from pathlib import Path
out,parent,rust,php=(Path(s).resolve() for s in sys.argv[1:5])
out.mkdir(parents=True,exist_ok=False);work=out/'sources';work.mkdir()
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
if sha(php)!='d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7':raise RuntimeError('incorrect PHP reference')
protocol=dict(seed=65401,sizes=[64,512,1024],reps=7,clock='wall monotonic ns including CLI startup',criteria='exact stdout, empty stderr, exit 0; descriptive only',php=sha(php),parent=sha(parent),candidate=sha(rust))
(out/'protocol.json').write_text(json.dumps(protocol,indent=2)+'\n')
build=lambda n:'$a=[];for($i=0;$i<'+str(n)+';$i++){$a[]=$i;}'
workloads={
 'byvalue_control':(lambda n:build(n)+'$s=0;foreach($a as $v){$s+=$v;}echo $s;',lambda n:str(n*(n-1)//2),True),
 'flat_alias_control':(lambda n:build(n)+'$r=&$a[0];$r=7;echo count($a),":",$a[0];',lambda n:f'{n}:7',True),
 'reference_plain':(lambda n:build(n)+'foreach($a as &$v){$v++;}unset($v);echo $a[0],":",$a['+str(n-1)+'];',lambda n:f'1:{n}',False),
 'reference_shared_active':(lambda n:build(n)+'$r=&$a[0];$b=$a;foreach($a as &$v){$v++;}unset($v);echo $a[0],":",$b[0],":",$a['+str(n-1)+'],":",$b['+str(n-1)+'];',lambda n:f'1:1:{n}:{n-1}',False),
}
rng=random.Random(protocol['seed']);summary=[]
def log(row):
    with (out/'raw.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
for case,(source,wanted,comparable) in workloads.items():
    for n in protocol['sizes']:
        p=work/f'{case}-{n}.php';p.write_text('<?php '+source(n))
        expected=wanted(n).encode();modes=['php','contiguous','segmented']+(['parent-contiguous','parent-segmented'] if comparable else [])
        data={m:[] for m in modes}
        for rep in range(protocol['reps']):
            order=modes.copy();rng.shuffle(order)
            for mode in order:
                args=[php,'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [parent if mode.startswith('parent-') else rust]+(['--segmented-arrays'] if mode.endswith('segmented') else [])
                t=time.perf_counter_ns()
                try:r=subprocess.run([str(x) for x in args+[p]],capture_output=True,timeout=90)
                except subprocess.TimeoutExpired as e:
                    log(dict(case=case,n=n,rep=rep,mode=mode,status='TIMEOUT',stdout=(e.stdout or b'').hex(),stderr=(e.stderr or b'').hex(),expected=expected.hex()));raise
                ns=time.perf_counter_ns()-t;good=r.returncode==0 and r.stdout==expected and not r.stderr
                log(dict(case=case,n=n,rep=rep,mode=mode,ns=ns,exit=r.returncode,stdout=r.stdout.hex(),stderr=r.stderr.hex(),expected=expected.hex(),valid=good))
                if not good:raise RuntimeError((case,n,mode))
                data[mode].append(ns)
        summary.append(dict(case=case,n=n,status='DESCRIPTIVE',median_ns={m:statistics.median(v) for m,v in data.items()},repeatability={m:max(v)/min(v) for m,v in data.items()}))
        (out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print('FOREACH_REFERENCE_MEASURE_CAPTURE: COMPLETE (descriptive only)')
