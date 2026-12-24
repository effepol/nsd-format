#!/usr/bin/env python3
"""Costruisce tutto: misure, figure, i due PDF e la pagina web, in `_costruito/`.

  costruisci.py --cli <novastitch> --motore <dst2nsd di oggi> --versioni <cartella>
                --banco <uscita di b6_b7_novastitch>

<cartella> contiene `dst2nsd-<tappa>` per ogni tappa di `versioni.json`: le
compila `prepara.sh`.
"""
import argparse
import html
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

QUI = Path(__file__).resolve().parent
MANUALI = QUI.parent
RADICE = MANUALI.parents[1]
FUORI = MANUALI / "_costruito"
# i ritagli sono in mm nel piano del `.nsd`
TERNE = {"605": ["lettere=48.6,52.25,78.6,63.4"], "612": ["lettere=28,174.5,98.5,204.5"], "501": []}
VERSIONI = {"605": [], "612": ["--ritaglio", "251,174.5,325,204.5"], "501": []}


def corri(script, *arg):
    subprocess.run([sys.executable, QUI / script, *map(str, arg)], check=True)


def git(*arg):
    return subprocess.run(["git", "-C", RADICE, *arg], check=True, capture_output=True,
                          text=True).stdout.strip()


def pagina_web(voci):
    righe = "\n".join(
        f'<h2>{html.escape(t)}</h2>\n<p>{html.escape(d)}</p>\n<p>{html.escape(v)}</p>\n'
        f'<p><a href="{f}">Scarica il PDF</a></p>' for t, d, v, f in voci)
    return f"""<!DOCTYPE html>
<html lang="it">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>NSD e Time Machine: i manuali</title>
<style>
body {{ font: 15px/1.5 "Liberation Mono", "Courier New", monospace; color: #000; background: #fff;
  max-width: 44rem; margin: 3rem auto; padding: 0 1rem; }}
h1, h2 {{ color: #cc121a; font-size: 1em; text-transform: uppercase; }}
h2 {{ border-top: 1px dotted #737373; padding-top: 1.2rem; margin-top: 2rem; }}
a {{ color: #000; }}
</style>
<h1>NSD e Time Machine: i manuali</h1>
{righe}
<h2>Il repository</h2>
<p><a href="https://github.com/effepol/nsd-format">github.com/effepol/nsd-format</a></p>
<p>Testi CC BY 4.0, codice e schemi MIT.</p>
</html>
"""


def main():
    a = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    for n in ("cli", "motore", "versioni", "banco"):
        a.add_argument(f"--{n}", type=lambda p: Path(p).resolve(), required=True)
    o = a.parse_args()
    img = FUORI / "immagini"
    img.mkdir(parents=True, exist_ok=True)

    voci = json.loads((MANUALI / "versioni.json").read_text())
    tappe, commit = [], {"cli": voci["cli"]["versione"]}
    oggi = git("rev-parse", "HEAD")
    for v in voci["motore"]:
        tappe.append(f"{v['tappa']}={o.versioni / ('dst2nsd-' + v['tappa'])}")
        commit[v["tappa"]] = v["commit"][:7]
    commit["raccolta"] = git("log", "-1", "--format=%h", "--abbrev=7", "--", "engine/tests/dst")
    shutil.copy(RADICE / "spec/recognition/config.default.json", img / "config.json")
    difetti = {n: {k: p["default"] for k, p in d.get("properties", {}).items() if "default" in p}
               for n, d in json.loads((RADICE / "schema/core.schema.json").read_text())["$defs"].items()}
    (img / "schema.json").write_text(json.dumps(difetti))
    (img / "commit.json").write_text(json.dumps(commit, indent=1))

    corri("logo.py", FUORI / "logo.png")
    corri("misure.py", o.cli, img / "raccolta.json", *tappe, "--oggi", o.motore,
          "--banco", o.banco)
    for n, ritagli in TERNE.items():
        corri("terna.py", o.motore, o.cli, img, n, *ritagli)
        corri("versioni.py", img, n, *tappe, *VERSIONI[n])
    corri("catena.py", o.motore, o.cli, img, "605", "48.6,51.8,78.6,63.4")
    corri("figure_nsd.py", o.cli, img, img / "605.nsd")

    motore = json.loads((img / "605.json").read_text())["motore"]
    data, breve = git("log", "-1", "--format=%cd", "--date=format:%d/%m/%Y"), oggi[:7]
    web = FUORI / "web"
    shutil.rmtree(web, ignore_errors=True)
    web.mkdir()
    fatti = []
    n, bozza = re.search(r"Specification ([\d.]+)( \(draft\))?", (RADICE / "SPEC.md").read_text()).groups()
    standard = f"standard {n}" + (" (bozza)" if bozza else "")
    for cartella, versione, testo in (
            ("time-machine", f"motore {motore}", "Il motore che traduce DST, PES e JEF in disegni modificabili."),
            ("nsd", standard, "Il formato aperto dei disegni da ricamo.")):
        m = json.loads((MANUALI / cartella / "manuale.json").read_text())
        riga = f"{versione} - {data} - commit {breve}"
        corri("genera.py", MANUALI / cartella / "manuale.json", web / m["file"], "--dati", img,
              "--versione", riga)
        fatti.append((m["titolo_pdf"], testo, riga, m["file"]))
    (web / "index.html").write_text(pagina_web(fatti))


if __name__ == "__main__":
    main()
