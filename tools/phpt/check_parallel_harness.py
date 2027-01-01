"""Audit every PHPT identity and comparison outcome across execution modes."""
import json
import sys
from pathlib import Path

def load(directory):
    directory = Path(directory)
    return (
        json.loads((directory / "resumen.json").read_text()),
        list(map(json.loads, (directory / "casos.jsonl").read_text().splitlines())),
    )

def verdict(row):
    public = ("phpt", "sha256", "referencia", "estado", "requisitos", "ini",
              "expectativa_sha256", "error_comparador")
    mode_fields = ("estado", "exit", "exit_esperado", "patron_coincide")
    return (
        tuple(row.get(field) for field in public),
        {mode: tuple(value.get(field) for field in mode_fields)
         for mode, value in row.get("modos", {}).items()},
    )

base, serial = load(sys.argv[1])
trial, parallel = load(sys.argv[2])
for field in ("protocolo", "identidad", "catalogo", "objetivo", "ejecutados", "pasan", "estados"):
    assert trial[field] == base[field], field
assert len(serial) == len(parallel) == trial["catalogo"]
differences = [old["phpt"] for old, new in zip(serial, parallel) if verdict(old) != verdict(new)]
print(f"{len(serial)} PHPT comparados. {len(differences)} diferencias.")
for name in differences:
    print(name)
if differences:
    raise SystemExit(1)
for old, new in zip(serial, parallel):
    if old.get("misma_salida_en_ambos_modos") != new.get("misma_salida_en_ambos_modos"):
        print(f"Desigualdad de salida entre modos, sin cambio de veredicto: {old['phpt']}")
