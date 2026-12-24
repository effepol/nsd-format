#!/usr/bin/env python3
"""Il manuale NSD contro gli schemi: vince lo schema.

- ogni blocco di codice che è un documento `.nsd` intero è valido;
- ogni campo nominato nella prima colonna di una tabella esiste negli schemi.
"""
import json
import re
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

RADICE = Path(__file__).resolve().parents[3]
schemi = [json.loads((RADICE / f"schema/{n}.schema.json").read_text()) for n in ("nsd", "core")]
registro = Registry().with_resources((s["$id"], Resource.from_contents(s)) for s in schemi)
prova = Draft202012Validator(schemi[0], registry=registro)
noti, riservati = set(), set(re.findall(r"^- `\"?(\w+)", (RADICE / "SPEC.md").read_text(), re.M))
riservati |= set(re.findall(r"`(\w+)`", (RADICE / "SPEC.md").read_text().split("## 12.")[1].split("## 13.")[0]))


def raccogli(x):
    if isinstance(x, dict):
        if isinstance(x.get("properties"), dict):
            noti.update(x["properties"])
        noti.update(v for v in x.get("enum", []) if isinstance(v, str))
        if isinstance(x.get("const"), str):
            noti.add(x["const"])
        for v in x.values():
            raccogli(v)
    elif isinstance(x, list):
        for v in x:
            raccogli(v)


raccogli(schemi)
errori, documenti, campi = [], 0, 0
for f in sorted((RADICE / "docs/manuali/nsd").glob("*/*.md")):
    testo = f.read_text()
    for b in re.findall(r"^```\w*\n(.*?)\n```$", testo, re.S | re.M):
        if '"version": 1' in b:
            documenti += 1
            errori += [f"{f.parent.name}/{f.name}: {e.json_path} {e.message}" for e in prova.iter_errors(json.loads(b))]
    for cella in re.findall(r"^\| ([^|]*`[^|]*) \|", testo, re.M):
        for nome in re.findall(r"`([\w.]+)`", cella):
            campi += 1
            if any(p not in noti | riservati for p in nome.split(".")):
                errori.append(f"{f.parent.name}/{f.name}: `{nome}` non è negli schemi")
print(f"{documenti} documenti, {campi} campi")
if errori or not documenti:
    sys.exit("\n".join(errori) or "nessun documento trovato")
