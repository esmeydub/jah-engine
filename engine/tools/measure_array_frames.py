#!/usr/bin/env python3
"""Same PHP source; new domain not available in baseline. Timing and RSS separate."""
import json, random, statistics, subprocess, sys, time
from pathlib import Path
out,rust,php=map(Path,sys.argv[1:4]);oracle='--oracle-only' in sys.argv[4:]
work=out/'array-frame-bench';work.mkdir();rng=random.Random(6507);rows=[];rss=[]
workloads={
 'local_table':('function f($v){$a=[$v];$r=&$a[0];$r++;return $r;}$s=0;','$s+=f($i);','echo $s;',lambda n:str(n*(n+1)//2)),
 'byvalue_single':('function f($a){$a[0]++;return $a[0];}$a=[1];$r=&$a[0];unset($r);$s=0;','$s+=f($a);','echo $s,":",$a[0];',lambda n:f'{2*n}:1'),
 'byvalue_active':('function f($a){$a[0]++;return $a[0];}$a=[1];$r=&$a[0];$s=0;','$s=f($a);','echo $s,":",$r;',lambda n:f'{n+1}:{n+1}'),
 'forward_array':('function f($a){return g($a);}function g($a){$a[0]++;return $a[0];}$a=[1];$r=&$a[0];unset($r);$s=0;','$s+=f($a);','echo $s,":",$a[0];',lambda n:f'{2*n}:1'),
}
def cmd(mode,p):
    return ([str(php),'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0'] if mode=='php' else [str(rust)]+(['--segmented-arrays'] if mode=='segmented' else []))+[str(p.resolve())]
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
        for rep in range(1 if oracle else 7):
            modes=['php'] if oracle else ['php','contiguous','segmented'];rng.shuffle(modes)
            for mode in modes:
                t=time.perf_counter_ns();r=subprocess.run(cmd(mode,p),capture_output=True,timeout=60);elapsed=time.perf_counter_ns()-t
                verify(r,wanted,(case,n,mode))
                row=dict(case=case,n=n,mode=mode,rep=rep,elapsed_ns=elapsed);rows.append(row)
                with (out/'array-frame-bench.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
        if oracle:print('ARRAY_FRAME_BENCH_ORACLE',case,n,'PASS');continue
        samples={m:[r['elapsed_ns'] for r in rows if r['case']==case and r['n']==n and r['mode']==m] for m in ('php','contiguous','segmented')}
        print('ARRAY_FRAME_BENCH',json.dumps(dict(case=case,n=n,**{m:statistics.median(v)/1e6 for m,v in samples.items()},repeatability={m:max(v)/min(v) for m,v in samples.items()})),'DESCRIPTIVE',flush=True)
        if n==65536:
            for mode in ('php','contiguous','segmented'):
                for rep in range(3):
                    before=measure_rss(['/bin/true'],b'',('rss-floor-before',case,n,mode))
                    peak=measure_rss(cmd(mode,p),wanted,('rss',case,n,mode))
                    after=measure_rss(['/bin/true'],b'',('rss-floor-after',case,n,mode))
                    floor=max(before,after)
                    rss.append(dict(case=case,n=n,mode=mode,rep=rep,wait4_peak_rss_kib=peak,launcher_floor_kib=floor,above_floor=peak>floor))
                group=[r for r in rss if r['case']==case and r['mode']==mode]
                print('ARRAY_FRAME_RSS',json.dumps(dict(case=case,n=n,mode=mode,wait4_peak_rss_kib=statistics.median([r['wait4_peak_rss_kib'] for r in group]),launcher_floor_kib=statistics.median([r['launcher_floor_kib'] for r in group]),above_floor_samples=sum(r['above_floor'] for r in group))),'DESCRIPTIVE_LAUNCHER_FLOOR',flush=True)
assert len(rows)==(12 if oracle else 252)
if not oracle:
    (out/'array-frame-rss.json').write_text(json.dumps(rss,indent=2)+'\n')
    assert len(rss)==36
    print('ARRAY_FRAME_RSS_MEASUREMENTS:',len(rss));print('ARRAY_FRAME_RSS_CAPTURE: PASS (Linux wait4 raw peak RSS KiB with launcher floor)')
print('ARRAY_FRAME_BENCH_MEASUREMENTS:',len(rows));print('ARRAY_FRAME_BENCH_CAPTURE: PASS (descriptive only)')
