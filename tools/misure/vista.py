#!/usr/bin/env python3
"""B.8: il disegno intero ricucito contro l'originale (contratto §4.9).

  vista.py <CLI> <dst2nsd> [--immagini <cartella>] [--rapporto <file.json>]
           [--altri <file.dst> ...] [604 605 ...]

B.6 e B.7 guardano un oggetto alla volta e non vedono l'ordine né i
collegamenti. Per ogni DST della raccolta:

- area      quanto coperto hanno in comune, 2·|A∩B| / (|A|+|B|), con il filo
            largo 0,4 mm e i buchi chiusi fino a 1 mm;
- direz.    errore medio di direzione del filo che resta sopra, su quadretti
            di 1 mm;
- tagli     come li legge il motore (`stitches.trims`);
- in più    mm di filo cucito a più di 0,9 mm da ogni filo dell'originale;
- in meno   lo stesso, al contrario;
- lontani   penetrazioni dell'originale a più di 0,45 mm dal filo ricucito, e la
            distanza della peggiore. Vede la riga persa a un capo, che area e
            «in meno» non vedono. Nel rapporto ci sono i loro record;
- punti.

`--altri` misura anche DST fuori dalla raccolta, fuori dal totale: per i disegni
che restano in locale. Non si usa nel CI.

Si riporta soltanto: non c'è soglia. Esce con errore solo se un file non si
traduce o non si ricuce. Le immagini hanno originale, ricucito e differenze
(rosso in più, blu in meno); i colori sono inventati, il DST non li contiene.
Limiti: un filo sopra il proprio ricamo non è «in più»; negli anelli radi (020,
022) i giri sfasati contano come filo in più e in meno.
"""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

import cv2
import numpy as np
import pyembroidery as pe

RACCOLTA = Path(__file__).resolve().parents[2] / "engine/tests/dst"
R = 10  # celle per mm
FILO, LONTANO, CHIUDI = 4, 18, 11  # filo 0,4 mm; 0,9 mm per lato; buchi 1 mm
PERSO = 0.45  # mm: una penetrazione più lontana dal filo ricucito
CORTO = 0.8  # mm: un punto più corto non dice la direzione
LATO = 2000  # lato massimo di un disegno nelle immagini, px
COLORI = [(200, 90, 30), (40, 40, 200), (60, 140, 40), (20, 170, 220),
          (150, 50, 120), (30, 120, 240), (150, 150, 40), (70, 70, 70)]


def leggi(f):
    """I tratti cuciti (x0, y0, x1, y1 in mm, colore) e il numero di punti.

    Uno o due salti tra due punti sono un punto lungo; da tre è un taglio.
    """
    tratti, colore, punti, salti, prima = [], 0, 0, 0, None
    for x, y, k in pe.read(str(f)).stitches:
        k &= 0xFF
        qui = (x / 10, y / 10)
        if k == pe.STITCH:
            punti += 1
            if prima and salti < 3:
                tratti.append((*prima, *qui, colore))
            prima, salti = qui, 0
        elif k == pe.JUMP:
            salti += 1
        else:
            colore += k in (pe.COLOR_CHANGE, pe.STOP)
            prima = None
    return np.array(tratti, float).reshape(-1, 5), punti


def dipingi(t, origine, forma, larghezza):
    m = np.zeros(forma, np.uint8)
    p = np.rint((t[:, :4] - np.tile(origine, 2)) * R).astype(int)
    for a, b, c, d in p.tolist():
        cv2.line(m, (a, b), (c, d), 255, larghezza)
    return m


def direzioni(t, origine, forma):
    """Direzione del filo in cima, in angolo doppio, per quadretti di 1 mm."""
    d = t[:, 2:4] - t[:, :2]
    lungo = np.hypot(d[:, 0], d[:, 1]) >= CORTO
    t, d = t[lungo], d[lungo]
    grado = 1 + np.rint(np.degrees(np.arctan2(d[:, 1], d[:, 0])) % 180).astype(int) % 180
    m = np.zeros(forma, np.uint8)
    p = np.rint((t[:, :4] - np.tile(origine, 2)) * R).astype(int)
    for (a, b, c, e), g in zip(p.tolist(), grado.tolist()):
        cv2.line(m, (a, b), (c, e), g, FILO)
    doppio = np.radians(2.0 * (np.arange(256) - 1))
    piccolo = (forma[1] // R, forma[0] // R)
    taglio = m[:piccolo[1] * R, :piccolo[0] * R]
    out = []
    for f in (np.cos, np.sin):
        tavola = f(doppio).astype(np.float32)
        tavola[0] = 0
        out.append(cv2.resize(tavola[taglio], piccolo, interpolation=cv2.INTER_AREA))
    return out


def lontani(aghi, t):
    """Le penetrazioni (record, x, y) a più di `PERSO` dai tratti: record e mm."""
    if not len(aghi) or not len(t):
        return []
    xy = np.vstack([aghi[:, 1:], t[:, :2], t[:, 2:4]])
    origine = xy.min(0) - 2
    w, h = ((xy.max(0) - origine + 2) * R).astype(int)
    # Sulla griglia si scartano le vicine; le altre, poche, si misurano esatte.
    m = cv2.bitwise_not(dipingi(t, origine, (int(h), int(w)), 1))
    d = cv2.distanceTransform(m, cv2.DIST_L2, cv2.DIST_MASK_PRECISE) / R
    x, y = np.rint((aghi[:, 1:] - origine) * R).astype(int).T
    p, v = t[:, :2], t[:, 2:4] - t[:, :2]
    lungo = np.maximum((v * v).sum(1), 1e-12)
    out = []
    for n, *q in aghi[d[y, x] > PERSO - 0.2]:
        k = np.clip(((q - p) * v).sum(1) / lungo, 0, 1)
        mm = np.hypot(*(p + v * k[:, None] - q).T).min()
        if mm > PERSO:
            out.append([int(n), round(float(mm), 2)])
    return out


def misura(a, b):
    if not len(a) or not len(b):
        return None
    punti = np.vstack([a[:, :2], a[:, 2:4], b[:, :2], b[:, 2:4]])
    origine = punti.min(0) - 2
    w, h = ((punti.max(0) - origine + 2) * R).astype(int)
    forma = (int(h), int(w))
    fa, fb = (dipingi(t, origine, forma, FILO) for t in (a, b))
    k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (CHIUDI, CHIUDI))
    ca, cb = (cv2.morphologyEx(m, cv2.MORPH_CLOSE, k) for m in (fa, fb))
    comune = cv2.countNonZero(cv2.bitwise_and(ca, cb))
    area = 2 * comune / max(1, cv2.countNonZero(ca) + cv2.countNonZero(cb))
    (ax, ay), (bx, by) = (direzioni(t, origine, forma) for t in (a, b))
    si = (np.hypot(ax, ay) > 0.2) & (np.hypot(bx, by) > 0.2)
    giro = np.degrees(np.abs(np.arctan2(ax * by - ay * bx, ax * bx + ay * by))) / 2
    direzione = float(giro[si].mean()) if si.any() else 0.0

    def fuori(t, altro):
        m = cv2.bitwise_and(dipingi(t, origine, forma, 3),
                            cv2.bitwise_not(dipingi(altro, origine, forma, LONTANO)))
        return m, cv2.countNonZero(m) / R / 3

    (piu, mm_piu), (meno, mm_meno) = fuori(b, a), fuori(a, b)
    esito = {"area": round(100 * area, 1), "direzione": round(direzione, 1),
             "in_piu_mm": round(mm_piu, 1), "in_meno_mm": round(mm_meno, 1)}
    return esito, origine, forma, piu, meno


def immagine(f, a, b, origine, forma, piu, meno, titolo):
    s = min(2.0, LATO / max(forma))
    w, h = int(forma[1] * s), int(forma[0] * s)
    filo = max(1, round(FILO * s * 0.9))
    quadri = []
    for t in (a, b):
        q = np.full((h, w, 3), 246, np.uint8)
        p = np.rint((t[:, :4] - np.tile(origine, 2)) * R * s).astype(int)
        for (x, y, u, v), c in zip(p.tolist(), t[:, 4].astype(int).tolist()):
            colore = COLORI[c % len(COLORI)]
            if filo > 2:
                cv2.line(q, (x, y), (u, v), [i // 2 for i in colore], filo, cv2.LINE_AA)
                cv2.line(q, (x, y), (u, v), colore, filo - 2, cv2.LINE_AA)
            else:
                cv2.line(q, (x, y), (u, v), colore, filo, cv2.LINE_AA)
        quadri.append(q)
    q = cv2.addWeighted(quadri[0], 0.25, np.full_like(quadri[0], 246), 0.75, 0)
    largo = np.ones((5, 5), np.uint8)
    for m, colore in ((meno, (220, 80, 0)), (piu, (0, 0, 230))):
        q[cv2.resize(cv2.dilate(m, largo), (w, h), interpolation=cv2.INTER_NEAREST) > 0] = colore
    quadri.append(q)
    corpo = (cv2.vconcat if w > h else cv2.hconcat)(quadri)
    testa = np.full((60, corpo.shape[1], 3), 246, np.uint8)
    scala = min(0.8, corpo.shape[1] / (20 * len(titolo)))
    cv2.putText(testa, titolo, (12, 38), cv2.FONT_HERSHEY_SIMPLEX, scala, (30, 30, 30), 1,
                cv2.LINE_AA)
    cv2.imwrite(str(f), cv2.vconcat([testa, corpo]),
                [cv2.IMWRITE_JPEG_QUALITY, 88])


def main():
    arg = argparse.ArgumentParser(description=__doc__,
                                  formatter_class=argparse.RawDescriptionHelpFormatter)
    arg.add_argument("cli")
    arg.add_argument("motore")
    arg.add_argument("file", nargs="*")
    arg.add_argument("--altri", type=Path, nargs="+", default=[])
    arg.add_argument("--immagini", type=Path)
    arg.add_argument("--rapporto", type=Path)
    o = arg.parse_args()
    if o.immagini:
        o.immagini.mkdir(parents=True, exist_ok=True)
    esito, errori = {}, []
    print("| File | Area | Direz. | Tagli | In più mm | In meno mm | Lontani (max mm) | Punti |")
    print("|---|---|---|---|---|---|---|---|")
    with tempfile.TemporaryDirectory() as tmp:
        nsd, dst, st = (f"{tmp}/uno.{e}" for e in ("nsd", "dst", "json"))

        def letto(f):
            subprocess.run([o.motore, f, "-o", st, "--stop-after", "read", "--force"],
                           check=True, capture_output=True)
            return json.loads(Path(st).read_text())

        raccolta = [(f, f.parent.name) for f in sorted(RACCOLTA.glob("*/*.dst"))]
        raccolta = [(f, n) for f, n in raccolta if not o.file or n[:3] in o.file]
        for f, nome in raccolta + [(f, f.stem) for f in o.altri]:
            try:
                subprocess.run([o.motore, f, "-o", nsd, "--force"], check=True,
                               capture_output=True)
                subprocess.run([o.cli, "convert", nsd, dst], check=True, capture_output=True)
                prima = letto(f)
                dopo = letto(dst)
                t = [len(prima["trims"]), len(dopo["trims"])]
            except subprocess.CalledProcessError as e:
                errori.append(f"{nome}: {e}")
                continue
            (a, pa), (b, pb) = leggi(f), leggi(dst)
            m = misura(a, b)
            if m is None:
                print(f"| {nome} | nessun tratto cucito di seguito |  | {t[0]} -> {t[1]} |  |  |  | {pa} -> {pb} |")
                continue
            v, *resto = m
            aghi, rifatti = (np.array([(i, *c[:2]) for i, c in enumerate(d["records"])
                                       if c[2] == "stitch"], float) for d in (prima, dopo))
            # Anche i buchi del ricucito: uno solo tra due tagli non fa un tratto.
            persi = lontani(aghi, np.vstack([b[:, :4], rifatti[:, [1, 2, 1, 2]]]))
            peggio = f" ({max(mm for _, mm in persi):.1f})" if persi else ""
            v.update(tagli=t, punti=[pa, pb], lontani=persi)
            esito[nome] = v
            print(f"| {nome} | {v['area']:.1f}% | {v['direzione']:.1f}° | {t[0]} -> {t[1]} "
                  f"| {v['in_piu_mm']:.1f} | {v['in_meno_mm']:.1f} | {len(persi)}{peggio} | {pa} -> {pb} |", flush=True)
            if o.immagini:
                titolo = (f"{nome[:3]}  originale / ricucito / rosso in piu', blu in meno   "
                          f"area {v['area']:.1f}%  tagli {t[0]} -> {t[1]}")
                immagine(o.immagini / f"{nome}.jpg", a, b, *resto, titolo)
    totale = [v for k, v in esito.items() if k not in {f.stem for f in o.altri}]
    n = max(1, len(totale))

    def somma(k):
        return sum(v[k] for v in totale)

    def coppia(k):
        return " -> ".join(str(sum(v[k][i] for v in totale)) for i in (0, 1))

    print(f"| **{len(totale)} file** | {somma('area') / n:.1f}% | {somma('direzione') / n:.1f}° "
          f"| {coppia('tagli')} | {somma('in_piu_mm'):.1f} | {somma('in_meno_mm'):.1f} "
          f"| {sum(len(v['lontani']) for v in totale)} | {coppia('punti')} |")
    if o.rapporto:
        o.rapporto.write_text(json.dumps(esito, indent=1, ensure_ascii=False))
    if errori:
        raise SystemExit("\n".join(errori))


if __name__ == "__main__":
    main()
