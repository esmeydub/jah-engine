"""Controlled A/B of identical scalar batch probes, CPU affinity, fixed in-process and block warmup."""
import hashlib,json,os,statistics as st,subprocess,sys
from pathlib import Path
out,old,new=map(Path,sys.argv[1:4]);allowed=sorted(os.sched_getaffinity(0));cpu=next((c for c in allowed if c!=0),allowed[0]);os.sched_setaffinity(0,{cpu})
assert os.sched_getaffinity(0)=={cpu}
base_version,candidate_version=sys.argv[4:6]
assert base_version!=candidate_version
versions={base_version:old,candidate_version:new};sizes=(4096,65536,262144);rows=[]
SESSIONS=8; REPS=21; WARMUP=4
BATCH={4096:(64,8),65536:(8,2),262144:(2,1)}
# Fixed design, no retries or outlier removal. Retain warmup observations separately.
def observe(v,n,session,run,rep):
    p=subprocess.run([str(versions[v]),'bench',str(n)],check=True,capture_output=True,text=True,timeout=60)
    size,total_ns,checksum,count,warmup_ns,inside=map(int,p.stdout.strip().split(','))
    if p.stderr.strip() or size!=n or total_ns<=0 or warmup_ns<=0 or (count,inside)!=BATCH[n] or checksum!=n*(n-1)//2:raise RuntimeError('invalid observation')
    return dict(session=session,n=n,run=run,version=v,rep=rep,ns=total_ns/count,total_ns=total_ns,checksum=checksum,batch_count=count,internal_warmup_count=inside,internal_warmup_ns=warmup_ns)
with (out/'scalar-dispatch-raw.jsonl').open('x') as f, (out/'scalar-dispatch-warmup.jsonl').open('x') as warm:
    for session in range(1,SESSIONS+1):
        a,b=versions;order=(a,b,b,a) if session%2 else (b,a,a,b)
        for n in sizes:
            for run,v in enumerate(order,1):
                for rep in range(1,WARMUP+1):
                    warm.write(json.dumps(observe(v,n,session,run,rep))+'\n');warm.flush()
                for rep in range(1,REPS+1):
                    row=observe(v,n,session,run,rep);rows.append(row);f.write(json.dumps(row)+'\n');f.flush()
        print(f'SCALAR_DISPATCH_SESSION {session}/{SESSIONS}: PASS',flush=True)
assert len(rows)==SESSIONS*len(sizes)*4*REPS==2016
results=[]
for n in sizes:
    ratios=[];controls={v:[] for v in versions};samples={v:[] for v in versions}
    for session in range(1,SESSIONS+1):
        med={}
        for v in versions:
            group=[r for r in rows if r['n']==n and r['session']==session and r['version']==v];runs=sorted({r['run'] for r in group})
            assert len(runs)==2 and len(group)==2*REPS
            run_med=[st.median(r['ns'] for r in group if r['run']==run) for run in runs]
            controls[v].append(max(run_med)/min(run_med));samples[v].extend(r['ns'] for r in group);med[v]=st.median(r['ns'] for r in group)
        ratios.append(med[candidate_version]/med[base_version])
    ratio=st.median(ratios);repeat={v:st.median(c) for v,c in controls.items()};threshold=1.15
    passed=ratio<=threshold and all(x<=1.15 for x in repeat.values());medians={v:st.median(s) for v,s in samples.items()}
    results.append(dict(n=n,median_ns=medians,session_ratios=ratios,median_ratio=ratio,threshold=threshold,repeatability=controls,repeatability_median=repeat,passed=passed))
    print(f'SCALAR_DISPATCH N={n} medians={medians} ratio={ratio:.4f} repeatability={repeat} '+('PASS' if passed else 'FAIL'),flush=True)
ok=all(r['passed'] for r in results)
(out/'scalar-dispatch-regression.json').write_text(json.dumps(dict(protocol='FIXED_BATCH_V1',batch_design=BATCH,measured_executions=sum(r['batch_count'] for r in rows),internal_warmup_executions=sum(r['internal_warmup_count'] for r in rows),measurements=len(rows),sessions=SESSIONS,reps_per_run=REPS,warmup_per_run=WARMUP,warmup_observations=SESSIONS*len(sizes)*4*WARMUP,cpu=cpu,original_allowed=allowed,binary_hashes={v:hashlib.sha256(p.read_bytes()).hexdigest() for v,p in versions.items()},results=results,gate='PASS' if ok else 'REJECT'),indent=2)+'\n')
print('SCALAR_DISPATCH_BATCH_EXECUTIONS:',sum(r['batch_count'] for r in rows));print('SCALAR_DISPATCH_INTERNAL_WARMUPS_MEASURED_BLOCKS:',sum(r['internal_warmup_count'] for r in rows));print('SCALAR_DISPATCH_MEASUREMENTS:',len(rows));print('SCALAR_DISPATCH_WARMUP_OBSERVATIONS:',SESSIONS*len(sizes)*4*WARMUP);print('SCALAR_DISPATCH_GATE:', 'PASS' if ok else 'REJECT');sys.exit(0 if ok else 3)
