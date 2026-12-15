#!/usr/bin/env python3
"""Compare the exact R45-C PHPT cut with R46 without changing PHPT expectations."""
import argparse
import hashlib
import json
from pathlib import Path

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def load(path):
    summary = json.loads((path / 'resumen.json').read_text())
    rows = {}
    for line in (path / 'casos.jsonl').read_text().splitlines():
        row = json.loads(line)
        key = row['phpt']
        if key in rows:
            raise ValueError('Duplicate PHPT: ' + key)
        rows[key] = row
    return summary, rows

def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ('baseline', 'current', 'rust', 'out'):
        p.add_argument('--' + name, type=Path, required=True)
    a = p.parse_args()
    old, before = load(a.baseline)
    new, after = load(a.current)
    assert old['protocolo'] == new['protocolo'] == 'zend-8.4.27-phpt-v4'
    assert old['pasan'] == 638
    for name, expected in [('catalogo',5050),('objetivo',4920),('ejecutados',4610)]:
        assert old[name] == new[name] == expected, name
    assert old['identidad']['rust_sha256'] == '597eab0e2d2cf138df831e1aee2d30360ceddc9ada148e65501da0d6fc871b9c'
    assert new['identidad']['rust_sha256'] == sha(a.rust)
    assert old['identidad']['php_sha256'] == 'd56e9b992bd9aad066838580654d25e0e09ae67d2bcb0235f041817d968fb8a7'
    assert {k:v for k,v in old['identidad'].items() if k != 'rust_sha256'} == {k:v for k,v in new['identidad'].items() if k != 'rust_sha256'}
    assert before.keys() == after.keys() and len(before) == 5050
    gained, lost, gained_modes, lost_modes = [], [], [], []
    for key in sorted(before):
        previous, current = before[key], after[key]
        for field in ('sha256','referencia'):
            assert previous[field] == current[field], (key, field)
        if previous['estado'] != 'PASS' and current['estado'] == 'PASS':
            gained.append(key)
        if previous['estado'] == 'PASS' and current['estado'] != 'PASS':
            lost.append(key)
        for mode in ('contiguous','segmented'):
            x = previous.get('modos', {}).get(mode, {}).get('estado')
            y = current.get('modos', {}).get(mode, {}).get('estado')
            if x == 'PASS' and y != 'PASS':
                lost_modes.append([key,mode])
            if x != 'PASS' and y == 'PASS':
                gained_modes.append([key,mode])
    assert sum(x['estado']=='PASS' for x in before.values()) == 638
    assert sum(x['estado']=='PASS' for x in after.values()) == new['pasan'] == 638+len(gained)-len(lost)
    result = {'status':'FAIL' if lost or lost_modes else 'PASS', 'baseline':'R45-C', 'parent_pass':638,'candidate_pass':new['pasan'],'target':4920,'gained':gained,'lost':lost,'gained_modes':gained_modes,'lost_modes':lost_modes,'candidate_sha256':sha(a.rust)}
    a.out.write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n')
    print(f"PHPT_GATE={result['status']} PASS={new['pasan']}/4920 GANADAS={len(gained)} PERDIDAS={len(lost)} PERDIDAS_MODO={len(lost_modes)}")
    return int(bool(lost or lost_modes))

if __name__ == '__main__':
    raise SystemExit(main())
