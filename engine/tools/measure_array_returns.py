#!/usr/bin/env python3
"""C01 returned tables: PHP, candidate, baseline for ordinary case. Descriptive wall/RSS."""
import json, random, statistics, subprocess, sys, time
from pathlib import Path
out,old,rust,php=map(Path,sys.argv[1:5]);oracle='--oracle-only' in sys.argv[5:]
work=out/'array-return-bench';work.mkdir();rng=random.Random(65102);rows=[];rss=[]
workloads={
 'ordinary':('function f($n){return [$n,2];}$a=[0];',' $a=f($i);','echo $a[0],":",count($a);',lambda n:f'{n-1}:2'),
 'active_root':('function f(&$a){$a[0]++;return $a;}$a=[1];$r=&$a[0];$b=[0];','$b=f($a);','echo $b[0],":",$r;',lambda n:f'{n+1}:{n+1}'),
 'local_single':('function f($x){$a=[$x];$r=&$a[0];return $a;}$a=[0];$b=[0];','$a=f($i);$b=$a;$b[0]=9;','echo $a[0],":",$b[0];',lambda n:f'{n-1}:9'),
 'release_result':('function f(&$x){$b=[0];$b[0]=&$x;$t=&$b;return $t;}$a=[1];','f($a[0]);','$b=$a;$b[0]=9;echo $a[0],":",$b[0];',lambda n:'1:9'),
}
def modes_for(case):
    return ['php','contiguous','segmented']+(['baseline-contiguous','baseline-segmented'] if case=='ordinary' else [])
def cmd(mode,p):
    return ([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(old if mode.startswith('baseline-') else rust)]+(['--segmented-arrays'] if mode.endswith('segmented') else []))+[str(p.resolve())]
def verify(r,wanted,context):
    if r.returncode or r.stderr or r.stdout!=wanted:raise RuntimeError((context,r.returncode,r.stdout,r.stderr,wanted))
# Linux wait4 returns per-child peak RSS in KiB, independently of wall-time samples.
def measure_rss(args,wanted,context):
    import os, signal, tempfile
    with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
        actions=[(os.POSIX_SPAWN_OPEN,0,'/dev/null',os.O_RDONLY,0),
                 (os.POSIX_SPAWN_DUP2,stdout.fileno(),1),
                 (os.POSIX_SPAWN_DUP2,stderr.fileno(),2)]
        pid=os.posix_spawn(args[0],args,os.environ,file_actions=actions)
        deadline=time.monotonic()+60
        while True:
            done,status,usage=os.wait4(pid,os.WNOHANG)
            if done:break
            if time.monotonic()>=deadline:
                try:os.kill(pid,signal.SIGKILL)
                except ProcessLookupError:pass
                os.wait4(pid,0)
                raise TimeoutError(context)
            time.sleep(0.001)
        stdout.seek(0);stderr.seek(0)
        result=subprocess.CompletedProcess(args,os.waitstatus_to_exitcode(status),stdout.read(),stderr.read())
        verify(result,wanted,context)
        peak=int(usage.ru_maxrss)
        if peak<0:raise RuntimeError(('invalid RSS',context,peak))
        return peak
for n in (4096,16384,65536):
    for case,(start,body,end,expected) in workloads.items():
        p=work/f'{case}-{n}.php';p.write_text(f'<?php {start}for($i=0;$i<{n};$i++){{{body}}}{end}');wanted=expected(n).encode()
        if not oracle and case!='ordinary':
            for mode in ('baseline-contiguous','baseline-segmented'):
                r=subprocess.run(cmd(mode,p),capture_output=True,timeout=60)
                row=dict(case=case,n=n,mode=mode,exit=r.returncode,stdout=r.stdout.hex(),stderr=r.stderr.hex())
                with (out/'array-return-baseline-support.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
                if r.returncode!=1 or r.stdout or b'compile error' not in r.stderr:raise RuntimeError(row)
        for rep in range(1 if oracle else 7):
            modes=['php'] if oracle else modes_for(case);rng.shuffle(modes)
            for mode in modes:
                t=time.perf_counter_ns();r=subprocess.run(cmd(mode,p),capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                verify(r,wanted,(case,n,mode))
                row=dict(case=case,n=n,mode=mode,rep=rep,elapsed_ns=elapsed);rows.append(row)
                with (out/'array-return-bench.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
        if oracle:print('ARRAY_RETURN_BENCH_ORACLE',case,n,'PASS');continue
        samples={m:[r['elapsed_ns'] for r in rows if r['case']==case and r['n']==n and r['mode']==m] for m in modes_for(case)}
        print('ARRAY_RETURN_BENCH',json.dumps(dict(case=case,n=n,**{m:statistics.median(v)/1e6 for m,v in samples.items()},repeatability={m:max(v)/min(v) for m,v in samples.items()})),'DESCRIPTIVE',flush=True)
        if n==65536:
            for mode in modes_for(case):
                for rep in range(3):
                    before=measure_rss(['/bin/true'],b'',('rss-floor-before',case,n,mode))
                    peak=measure_rss(cmd(mode,p),wanted,('rss',case,n,mode))
                    after=measure_rss(['/bin/true'],b'',('rss-floor-after',case,n,mode))
                    floor=max(before,after)
                    rss.append(dict(case=case,n=n,mode=mode,rep=rep,wait4_peak_rss_kib=peak,launcher_floor_kib=floor,above_floor=peak>floor))
                group=[r for r in rss if r['case']==case and r['mode']==mode]
                print('ARRAY_RETURN_RSS',json.dumps(dict(case=case,n=n,mode=mode,wait4_peak_rss_kib=statistics.median([r['wait4_peak_rss_kib'] for r in group]),launcher_floor_kib=statistics.median([r['launcher_floor_kib'] for r in group]),above_floor_samples=sum(r['above_floor'] for r in group))),'DESCRIPTIVE_LAUNCHER_FLOOR',flush=True)
assert len(rows)==(12 if oracle else 294)
if not oracle:
    (out/'array-return-rss.json').write_text(json.dumps(rss,indent=2)+'\n')
    assert len(rss)==42
    print('ARRAY_RETURN_RSS_MEASUREMENTS:',len(rss));print('ARRAY_RETURN_RSS_CAPTURE: PASS (Linux wait4 raw peak RSS KiB with launcher floor)')
print('ARRAY_RETURN_BENCH_MEASUREMENTS:',len(rows));print('ARRAY_RETURN_BENCH_CAPTURE: PASS (descriptive only)')
