#!/usr/bin/env python3
"""C04 only: fixed correctness/budget cases, not a benchmark; preserve partial evidence."""
import hashlib,json,subprocess,sys
from pathlib import Path
out,rust,php=map(lambda p:Path(p).resolve(),sys.argv[1:4])
if hashlib.sha256(php.read_bytes()).hexdigest()!='d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7':
    raise SystemExit('WRONG_PHP_REFERENCE')
fixtures=Path(__file__).resolve().parents[1]/'fixtures'/'c01_r4'
work=out/'c01-r4-budget';work.mkdir(parents=True,exist_ok=False)
exact=(fixtures/'local_single-65536.php').read_text()
assert exact.count('<65536;')==1
rows=work/'results.jsonl'
errors={b'execution error: ResourceLimit\n',b'execution error: Heap(WorkLimit)\n'}
def run(args,name,mode,expected,limited):
    try:
        p=subprocess.run(list(map(str,args)),capture_output=True,timeout=60)
        ok=(p.returncode==1 and p.stdout==b'' and p.stderr in errors) if limited else (p.returncode==0 and p.stdout==expected and p.stderr==b'')
        row=dict(case=name,mode=mode,exit=p.returncode,stdout=p.stdout.hex(),stderr=p.stderr.hex(),expected_stdout=expected.hex(),expected_kind='WORK_LIMIT' if limited else 'EXACT',passed=ok)
    except subprocess.TimeoutExpired as e:
        row=dict(case=name,mode=mode,exit=None,stdout=(e.stdout or b'').hex(),stderr=(e.stderr or b'').hex(),expected_stdout=expected.hex(),expected_kind='WORK_LIMIT' if limited else 'EXACT',passed=False,timeout=True)
    with rows.open('a') as f:f.write(json.dumps(row)+'\n')
    print('C01_R4_BUDGET',name,mode,'PASS' if row['passed'] else 'FAIL',flush=True)
    return row['passed']
def case(name,src,want,limit_seg=False):
    path=work/(name+'.php');path.write_text(src);expected=want.encode()
    results=[run([php,'-n','-d','opcache.enable=0','-d','opcache.enable_cli=0',path],name,'php',expected,False)]
    for mode in ('contiguous','segmented'):
        results.append(run([rust]+(['--segmented-arrays'] if mode=='segmented' else [])+[path],name,mode,expected,limit_seg and mode=='segmented'))
    return all(results)
results=[]
for n in (4096,16384,65026,65027,65028,65536,90000):
    src=exact if n==65536 else exact.replace('<65536;',f'<{n};')
    results.append(case(f'local_single-{n}',src,f'{n-1}:9',n==90000))
for name,(src,want) in json.loads((fixtures/'cross_cases.json').read_text()).items():
    results.append(case(name,src,want))
summary=dict(cases=len(results),executions=len(results)*3,passed=sum(results),gate='PASS' if all(results) else 'FAIL')
(work/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print('C01_R4_BUDGET_GATE:',summary['gate'],flush=True)
raise SystemExit(0 if all(results) else 1)
