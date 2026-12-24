#!/usr/bin/env python3
"""Un manuale: da una cartella di capitoli in Markdown a un PDF nello stile dei
manuali di NOVAstitch Designer (stampante ad aghi).

  genera.py <manuale.json> <uscita.pdf> --dati <cartella> --versione <testo>

Markdown ammesso, e nient'altro (un elemento sconosciuto è un errore):
  # 1. TITOLO             capitolo: rosso, con i puntini, nell'indice
  ## 1.1 Titolo           paragrafo: rosso, senza puntini
  testo                   paragrafo di testo
  - voce                  elenco
  (1) testo               legenda di un'immagine
  | chiave | valore |     tabella a due colonne, senza riga di intestazione
  **ATTENZIONE: ...**     avvertenza, in grassetto nero
  ![](immagine.png)       immagine a tutta larghezza; i pallini rossi numerati
                          stanno nel titolo: ![](a.png "1:0.02,0.05 2:0.35,0.05")
  ---                     pagina nuova
I numeri non si scrivono: {{605.punti_prima}} si legge da <dati>/605.json; se
manca, il manuale non si costruisce.

Lo stile (caratteri, misure, colori) è quello della skill del Signor Poletti e
non si cambia qui.
"""
import argparse
import json
import re
import textwrap
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas

CARATTERI = "/usr/share/fonts/truetype/"
REG = CARATTERI + "liberation/LiberationMono-Regular.ttf"
BLD = CARATTERI + "liberation/LiberationMono-Bold.ttf"
DOT = CARATTERI + "freefont/FreeMonoBold.ttf"  # i titoli a puntini
NERO, ROSSO, GRIGIO = (0, 0, 0), (0.80, 0.07, 0.10), (0.45, 0.45, 0.45)
W, H = 595.28, 841.89  # A4
MX, MT, MB = 44, 56, 46
FS, LH = 8.7, 11.0
LARGO = W - 2 * MX

pdfmetrics.registerFont(TTFont("M", REG))
pdfmetrics.registerFont(TTFont("MB", BLD))
CW = pdfmetrics.stringWidth("M", "M", FS)
COLS = int(LARGO / CW)


# --- puntini ---------------------------------------------------------------

def punti_da_immagine(img, passo):
    g = img.convert("L")
    w, h = g.size
    fuori = []
    for y in range(0, h - passo + 1, passo):
        for x in range(0, w - passo + 1, passo):
            cella = g.crop((x, y, x + passo, y + passo)).resize((1, 1), Image.BOX)
            buio = 1 - cella.getpixel((0, 0)) / 255
            if buio > 0.08:
                fuori.append((x / passo, y / passo, buio))
    return fuori, w // passo, h // passo


def disegna_punti(c, punti, righe, x0, y0, passo, colore=NERO, rmax=0.46):
    c.setFillColorRGB(*colore)
    for gx, gy, b in punti:
        c.circle(x0 + gx * passo, y0 + (righe - gy - 1) * passo,
                 passo * rmax * min(1.0, 0.35 + b), stroke=0, fill=1)


def titolo_punti(c, testo, y, passo):
    f = ImageFont.truetype(DOT, 13)
    im = Image.new("L", (int(f.getlength(testo)) + 3, 18), 0)
    d = ImageDraw.Draw(im)
    d.fontmode = "1"
    d.text((1, 0), testo, font=f, fill=255)
    punti = [(x, y_, 1.0) for y_ in range(im.height) for x in range(im.width)
             if im.getpixel((x, y_)) > 128]
    disegna_punti(c, punti, im.height, (W - im.width * passo) / 2, y, passo, ROSSO, 0.42)


# --- dal Markdown ai blocchi -------------------------------------------------

def numero(v):
    if isinstance(v, float):
        v = f"{v:g}"
    return str(v).replace(".", ",") if re.fullmatch(r"-?\d+\.\d+", str(v)) else str(v)


def riempi(testo, dati, dove):
    def valore(m):
        file, campo = m[1].split(".", 1)
        f = dati / f"{file}.json"
        if not f.exists():
            raise SystemExit(f"{dove}: manca {f}")
        d = json.loads(f.read_text())
        if campo not in d:
            raise SystemExit(f"{dove}: {campo} non è in {f.name}")
        return numero(d[campo])
    return re.sub(r"\{\{([\w.-]+)\}\}", valore, testo)


def blocchi(testo, dove):
    testo = re.sub(r"<!--.*?-->", "", testo, flags=re.S)
    fuori = []
    for pezzo in re.split(r"\n\s*\n", testo):
        aperto = None  # il blocco che la riga seguente continua
        for riga in pezzo.strip("\n").split("\n"):
            r = riga.strip().replace("`", "")
            if not r:
                continue
            if m := re.match(r"(#{1,2}) (.+)", r):
                fuori.append(["h" if m[1] == "#" else "h2", m[2]])
                aperto = None
            elif r == "---":
                fuori.append(["pagina"])
                aperto = None
            elif m := re.match(r'!\[[^\]]*\]\((\S+?)(?: "([^"]*)")?\)$', r):
                pallini = [(int(n), float(x), float(y))
                           for n, x, y in re.findall(r"(\d+):([\d.]+),([\d.]+)", m[2] or "")]
                fuori.append(["img", m[1], pallini])
                aperto = None
            elif m := re.match(r"\|\s*(.*?)\s*\|\s*(.*?)\s*\|$", r):
                fuori.append(["kv", m[1], m[2]])
                aperto = None
            elif m := re.match(r"\*\*(.+)\*\*$", r):
                fuori.append(["warn", m[1]])
                aperto = None
            elif r.startswith(("#", "|", ">", "```", "* ")):
                raise SystemExit(f"{dove}: elemento non ammesso: {r[:60]}")
            elif m := re.match(r"- (.+)", r):
                aperto = ["li", m[1]]
                fuori.append(aperto)
            elif m := re.match(r"(\(\d+\)) (.+)", r):
                aperto = ["num", m[1], m[2]]
                fuori.append(aperto)
            elif aperto:
                aperto[-1] += " " + r
            else:
                aperto = ["p", r]
                fuori.append(aperto)
        fuori.append(["vuoto"])
    return fuori


# --- impaginazione -----------------------------------------------------------

def righe(blocco, cartelle):
    """Un blocco in righe da stampare: (tipo, altezza, contenuto)."""
    t = blocco[0]
    if t == "h":
        return [("gap", LH * 0.7, None), ("h", LH, blocco[1])]
    if t == "h2":
        return [("h2", LH, blocco[1])]
    if t == "vuoto":
        return [("gap", LH * 0.5, None)]
    if t == "pagina":
        return [("pagina", 0, None)]
    if t == "img":
        f = next((c / blocco[1] for c in cartelle if (c / blocco[1]).exists()), None)
        if f is None:
            raise SystemExit(f"manca l'immagine {blocco[1]}")
        with Image.open(f) as im:
            return [("img", im.height * LARGO / im.width + 2, (f, blocco[2]))]
    if t == "kv":
        r = textwrap.wrap(blocco[2], COLS - 20) or [""]
        return [("t", LH, ((blocco[1].ljust(20) if i == 0 else " " * 20) + x, "M"))
                for i, x in enumerate(r)]
    stile = {"width": COLS, "break_long_words": False, "break_on_hyphens": False}
    if t == "li":
        r = textwrap.wrap(blocco[1], initial_indent="- ", subsequent_indent="  ", **stile)
    elif t == "num":
        r = textwrap.wrap(blocco[2], initial_indent=blocco[1] + " ",
                          subsequent_indent=" " * (len(blocco[1]) + 1), **stile)
    else:
        r = textwrap.wrap(blocco[1], **stile)
    return [("t", LH, (x, "MB" if t == "warn" else "M")) for x in r]


def impagina(tutti, cartelle):
    pagine, y = [[]], H - MT - 14
    comandi = [x for b in tutti for x in righe(b, cartelle)]
    for i, (k, h, d) in enumerate(comandi):
        if k == "gap":
            y -= h if pagine[-1] else 0
            continue
        serve = h
        if k in ("h", "h2"):  # un titolo resta con ciò che lo segue
            seguito = [x for x in comandi[i + 1:i + 5]]
            serve += next((x[1] for x in seguito if x[0] == "img"), 3 * LH)
        if k == "pagina" or y - serve < MB + 10:
            if pagine[-1]:
                pagine.append([])
            y = H - MT - 14
            if k == "pagina":
                continue
        pagine[-1].append((k, y, d))
        y -= h
    return [p for p in pagine if p]


def riga_tratteggiata(c, x0, y, x1):
    c.setStrokeColorRGB(*GRIGIO)
    c.setDash(1, 3)
    c.line(x0, y, x1, y)
    c.setDash()


def copertina(c, m, logo, versione, indice):
    if logo:
        punti, lc, lr = punti_da_immagine(logo, logo.width // 64)
        passo = 4.0
        disegna_punti(c, punti, lr, (W - lc * passo) / 2, H - 50 - lr * passo, passo)
        y = H - 50 - lr * passo - 26 - 18 * 5.4
        titolo_punti(c, m["titolo"], y, 5.4)
    else:  # senza logo: il nome, grande
        y = H - 70 - 18 * 15
        titolo_punti(c, m["titolo"], y, 15)
    y -= 6 + 18 * 3.2
    titolo_punti(c, m["sottotitolo"], y, 3.2)
    c.setFillColorRGB(*NERO)
    c.setFont("M", 8)
    for r in versione.split("\n"):
        y -= 14
        c.drawCentredString(W / 2, y, r)
    y -= 34
    riga_tratteggiata(c, MX + 30, y + 18, W - MX - 30)
    c.setFont("MB", 9)
    c.setFillColorRGB(*NERO)
    lung = int((LARGO - 60) / pdfmetrics.stringWidth("M", "MB", 9))
    for titolo, n in indice:
        coda = f" pag. {n:>2}"
        c.drawString(MX + 30, y, titolo + " " + "." * (lung - len(titolo) - 1 - len(coda)) + coda)
        y -= 15
    riga_tratteggiata(c, MX + 30, y + 6, W - MX - 30)
    c.setFont("M", 8)
    c.drawCentredString(W / 2, 40, m["firma"])
    c.showPage()


def pagina(c, m, logo, contenuto, n, totale):
    x = MX
    if logo:
        punti, lc, lr = punti_da_immagine(logo, logo.width // 32)
        disegna_punti(c, punti, lr, MX, H - 48, 0.95)
        x += lc * 0.95 + 8
    c.setFillColorRGB(*NERO)
    c.setFont("MB", 9)
    c.drawString(x, H - 36, m["testata"])
    c.setFillColorRGB(*ROSSO)
    c.drawRightString(W - MX, H - 36, "ITALIANO")
    riga_tratteggiata(c, MX, H - 52, W - MX)
    riga_tratteggiata(c, MX, 40, W - MX)
    c.setFillColorRGB(*NERO)
    c.setFont("M", 8)
    c.drawString(MX, 28, m["firma"])
    c.drawRightString(W - MX, 28, f"pag. {n}/{totale}")
    for k, y, d in contenuto:
        if k == "t":
            c.setFillColorRGB(*NERO)
            c.setFont(d[1], FS)
            c.drawString(MX, y - FS, d[0])
        elif k in ("h", "h2"):
            c.setFillColorRGB(*ROSSO)
            c.setFont("MB", FS + 1 if k == "h" else FS)
            c.drawString(MX, y - FS, d)
            if k == "h":
                wt = pdfmetrics.stringWidth(d + " ", "MB", FS + 1)
                c.setFillColorRGB(*NERO)
                c.setFont("M", FS)
                c.drawString(MX + wt, y - FS, "." * max(int((LARGO - wt) / CW), 0))
        elif k == "img":
            f, pallini = d
            with Image.open(f) as im:
                h = im.height * LARGO / im.width
            c.drawImage(ImageReader(str(f)), MX, y - h, LARGO, h)
            c.setStrokeColorRGB(*NERO)
            c.setLineWidth(0.6)
            c.rect(MX, y - h, LARGO, h, stroke=1, fill=0)
            for num, fx, fy in pallini:
                px, py = MX + fx * LARGO, y - fy * h
                c.setFillColorRGB(*ROSSO)
                c.setStrokeColorRGB(1, 1, 1)
                c.setLineWidth(0.8)
                c.circle(px, py, 5.6, stroke=1, fill=1)
                c.setFillColorRGB(1, 1, 1)
                c.setFont("MB", 7.5)
                c.drawCentredString(px, py - 2.6, str(num))
    c.showPage()


def main():
    a = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("manuale", type=Path)
    a.add_argument("uscita", type=Path)
    a.add_argument("--dati", type=Path, required=True)
    a.add_argument("--versione", required=True)
    o = a.parse_args()
    m = json.loads(o.manuale.read_text())
    qui = o.manuale.parent
    logo = Image.open(o.dati.parent / m["logo"]) if m.get("logo") else None
    tutti = []
    for f in m["capitoli"]:
        tutti += blocchi(riempi((qui / f).read_text(), o.dati, f), f)
    pagine = impagina(tutti, [o.dati, qui])
    indice = m.get("indice_previsto") or [
        (d, n) for n, p in enumerate(pagine, 2) for k, _, d in p if k == "h"]
    c = canvas.Canvas(str(o.uscita), pagesize=(W, H), initialFontName="M", invariant=1)
    c.setTitle(m["titolo_pdf"])
    c.setAuthor(m["firma"])
    copertina(c, m, logo, o.versione.replace("\\n", "\n"), indice)
    for n, p in enumerate(pagine, 2):
        pagina(c, m, logo, p, n, 1 + len(pagine))
    c.save()
    print(o.uscita, "pagine:", 1 + len(pagine))


if __name__ == "__main__":
    main()
