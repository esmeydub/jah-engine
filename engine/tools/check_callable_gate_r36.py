#!/usr/bin/env python3
"""Read-only, case-identity R36 PHPT non-regression gate against R35-C."""
import argparse
import csv
import hashlib
import json
from pathlib import Path

MODES=('contiguous','segmented')
EXPECTED={'catalogo':5050,'objetivo':4920,'ejecutados':4610}
PROTOCOL='zend-8.4.27-phpt-v4'
PHP='d56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7'
PARENT_CLI='c6c2176a6bc070ce6c82eca31e138185c58999116a0d3fc048dd241f54e00ebb'
EXIT_SHA='6ef80d649526d44cfa1f08057fcd9bcc6f45b5314e5f5be38edfe44fd092f143'

def sha(p):
    h=hashlib.sha256()
    with p.open('rb') as f:
        for data in iter(lambda:f.read(1024*1024),b''): h.update(data)
    return h.hexdigest()

def load(folder):
    summary=json.loads((folder/'resumen.json').read_text())
    cases={}
    with (folder/'casos.jsonl').open() as f:
        for line in f:
            entry=json.loads(line)
            key=entry['phpt']
            if key in cases: raise ValueError('duplicate '+key)
            cases[key]=entry
    return summary,cases

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('--baseline',type=Path,required=True)
    ap.add_argument('--current',type=Path,required=True)
    ap.add_argument('--rust',type=Path,required=True)
    ap.add_argument('--out',type=Path,required=True)
    a=ap.parse_args()
    if a.out.exists(): raise ValueError('output directory must not exist')
    a.out.mkdir(parents=True)
    parent, prior=load(a.baseline)
    now, present=load(a.current)
    checks=[]
    def check(name,condition):
        checks.append({'check':name,'passed':bool(condition)})
        if not condition: raise ValueError('gate failed: '+name)
    result={'status':'FAIL','checks':checks}
    try:
        check('protocol',parent['protocolo']==now['protocolo']==PROTOCOL)
        for field,value in EXPECTED.items():check('universe '+field,parent[field]==now[field]==value)
        check('parent total',parent['pasan']==611)
        check('parent CLI identity',parent['identidad']['rust_sha256']==PARENT_CLI)
        check('candidate CLI identity',now['identidad']['rust_sha256']==sha(a.rust))
        check('PHP reference identity',parent['identidad']['php_sha256']==now['identidad']['php_sha256']==PHP)
        check('official reference exits',parent['identidad']['salidas_php_sha256']==now['identidad']['salidas_php_sha256']==EXIT_SHA)
        check('catalog identity',parent['identidad']['catalogo_sha256']==now['identidad']['catalogo_sha256'])
        check('same case identities',prior.keys()==present.keys() and len(prior)==5050)
        check('same source bytes',all(prior[key]['sha256']==present[key]['sha256'] for key in prior))
        check('same official reference status',all(prior[key]['referencia']==present[key]['referencia'] for key in prior))
        gains=[];losses=[];losses_modes=[]; changed=[]
        for key,old in prior.items():
            new=present[key]
            before=old['estado']; after=new['estado']
            if before=='PASS' and after!='PASS': losses.append(key)
            if before!='PASS' and after=='PASS': gains.append(key)
            if before!=after:changed.append([key,before,after])
            for mode in MODES:
                old_mode=old.get('modos',{}).get(mode,{}).get('estado')
                new_mode=new.get('modos',{}).get(mode,{}).get('estado')
                if old_mode=='PASS' and new_mode!='PASS':losses_modes.append([key,mode])
        check('preserve all prior PASS identities',not losses)
        check('preserve PASS in each array mode',not losses_modes)
        check('candidate PASS count',sum(row['estado']=='PASS' for row in present.values())==now['pasan'])
        check('correct gain accounting',now['pasan']==611+len(gains)-len(losses))
        check('source SHA still immutable',sha(a.rust)==now['identidad']['rust_sha256'])
        result.update(status='PASS',parent_pass=611,candidate_pass=now['pasan'],gained=len(gains),lost=len(losses),lost_modes=len(losses_modes),changes=len(changed))
        with (a.out/'changes.tsv').open('w',newline='') as f:
            writer=csv.writer(f,delimiter='\t');writer.writerow(['case','previous','current']);writer.writerows(changed)
        (a.out/'gained.json').write_text(json.dumps(gains,indent=2)+'\n')
        print('R36_PHPT_GATE: PASS')
        print(f"PHPT: {now['pasan']}/4920; gained={len(gains)}; lost=0; lost_modes=0")
    finally:
        (a.out/'checks.json').write_text(json.dumps(result,indent=2)+'\n')
        files=sorted(p for p in a.out.iterdir() if p.is_file())
        (a.out/'MANIFEST.sha256').write_text(''.join(sha(p)+'  '+p.name+'\n' for p in files))

if __name__=='__main__':
    main()
