#!/usr/bin/env python3
"""Paired, descriptive CLI wall-time comparison, PHP and Rust baseline/candidate."""
import json, statistics, subprocess, sys, time
from pathlib import Path
out,base,cand,php=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:];work=out/'cow-inline-bench';work.mkdir()
workloads={
 'cow_after_call':('function f(&$x){$x++;}$a=[0];','f($a[0]);$b=$a;$b[0]=0;unset($b);','$a[0]===$i'),
 'singleton_copy':('$a=[1];$r=&$a[0];unset($r);$s=0;','$b=$a;$b[0]=2;$s+=$b[0];unset($b);','$s===2*$i && $a[0]===1'),
}
rows=[]
def run(exe,mode,p,n,case,session,block,version):
    cmd=([str(exe),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(exe)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
    t=time.perf_counter_ns();r=subprocess.run(cmd,capture_output=True,timeout=60);ns=time.perf_counter_ns()-t
    if r.returncode or r.stderr or r.stdout!=b'1':raise RuntimeError((case,n,mode,version,r.returncode,r.stdout,r.stderr))
    row=dict(case=case,n=n,mode=mode,session=session,block=block,version=version,elapsed_ns=ns)
    rows.append(row)
    with (out/'cow-inline-bench.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
    return ns
summary=[]
for n in (4096,16384,65536):
    for name,(setup,body,check) in workloads.items():
        p=work/f'{name}-{n}.php';p.write_text(f'<?php {setup}for($i=0;$i<{n};$i++){{{body}}}echo {check};')
        if oracle:run(php,'php',p,n,name,0,0,'php');continue
        php_ns=[]
        for session in range(4):
            php_ns.append(run(php,'php',p,n,name,session,0,'php'))
            modes=['contiguous','segmented'] if session%2==0 else ['segmented','contiguous']
            order=[('base',base),('candidate',cand),('candidate',cand),('base',base)] if session%2==0 else [('candidate',cand),('base',base),('base',base),('candidate',cand)]
            for mode in modes:
                for block,(version,exe) in enumerate(order):run(exe,mode,p,n,name,session,block,version)
        for mode in ('contiguous','segmented'):
            paired=[]; repeat_base=[]; repeat_candidate=[]
            for session in range(4):
                def vals(v):return [r['elapsed_ns'] for r in rows if r['case']==name and r['n']==n and r['mode']==mode and r['session']==session and r['version']==v]
                a,b=vals('base'),vals('candidate');paired.append(statistics.median(b)/statistics.median(a));repeat_base.append(max(a)/min(a));repeat_candidate.append(max(b)/min(b))
            def med(v):return statistics.median(r['elapsed_ns'] for r in rows if r['case']==name and r['n']==n and r['mode']==mode and r['version']==v)/1e6
            row=dict(case=name,n=n,mode=mode,php_ms=statistics.median(php_ns)/1e6,baseline_ms=med('base'),candidate_ms=med('candidate'),paired_ratio=statistics.median(paired),repeatability_base=statistics.median(repeat_base),repeatability_candidate=statistics.median(repeat_candidate))
            summary.append(row);print('COW_INLINE_BENCH',json.dumps(row),'DESCRIPTIVE',flush=True)
assert len(rows)==(6 if oracle else 216)
(out/'cow-inline-bench-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print('COW_INLINE_BENCH_MEASUREMENTS:',len(rows));print('COW_INLINE_BENCH_CAPTURE: PASS (descriptive only)')
