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
  | A | B | C |           tabella con intestazione, se la seconda riga è |---|---|:
                          le colonne si adattano, l'ultima va a capo
  ``` ... ```             codice o comandi, com'è, rientrato
  **ATTENZIONE: ...**     avvertenza, in grassetto nero
  ![](immagine.png)       immagine a tutta larghezza; i pallini rossi numerati
                          stanno nel titolo: ![](a.png "1:0.02,0.05 2:0.35,0.05")
                          una figura alta si stringe: ![](a.png "larga:0.7")
  ---                     pagina nuova
I numeri non si scrivono: {{605.punti_prima}} si legge da <dati>/605.json; se
manca, il manuale non si costruisce. Le soglie: {{config.coverage.cell}}.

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

# le parole che il generatore mette da sé, e come si scrivono i numeri
LINGUE = {"it": ("ITALIANO", "pag.", ",", ".", "nessuno"), "en": ("ENGLISH", "page", ".", ",", "none")}


def numero(v, lingua):
    _, _, virgola, migliaia, vuoto = LINGUE[lingua]
    if isinstance(v, list):
        return ", ".join(v) or vuoto
    if isinstance(v, int) and abs(v) >= 10000:
        return f"{v:,}".replace(",", migliaia)
    if isinstance(v, float):
        v = f"{v:.10g}"
    return str(v).replace(".", virgola) if re.fullmatch(r"-?\d+\.\d+", str(v)) else str(v)


def riempi(testo, dati, dove, lingua):
    def valore(m):
        file, campo = m[1].split(".", 1)
        f = dati / f"{file}.json"
        if not f.exists():
            raise SystemExit(f"{dove}: manca {f}")
        d = json.loads(f.read_text())
        for k in [campo] if campo in d else campo.split("."):
            if k not in d:
                raise SystemExit(f"{dove}: {campo} non è in {f.name}")
            d = d[k]
        return numero(d, lingua)
    return re.sub(r"\{\{([\w.-]+)\}\}", valore, testo)


def blocchi(testo, dove):
    testo = re.sub(r"<!--.*?-->", "", testo, flags=re.S)
    fuori = []
    # codice e tabelle con intestazione si tolgono prima, intere
    interi = []

    def metti(b):
        interi.append(b)
        return f"\n\n@@{len(interi) - 1}@@\n\n"

    testo = re.sub(r"^```\w*\n(.*?)\n```$", lambda m: metti(["codice", m[1].split("\n")]),
                   testo, flags=re.S | re.M)
    testo = re.sub(r"^(\|.*\|)\n\|[-| ]+\|\n((?:\|.*\|\n?)+)",
                   lambda m: metti(["tabella", [[x.strip().replace("`", "") for x in r.strip("| \n").split("|")]
                                                for r in [m[1], *m[2].strip().split("\n")]]]),
                   testo, flags=re.M)
    for pezzo in re.split(r"\n\s*\n", testo):
        if m := re.fullmatch(r"\s*@@(\d+)@@\s*", pezzo):
            fuori += [interi[int(m[1])], ["vuoto"]]
            continue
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
                larga = re.search(r"larga:([\d.]+)", m[2] or "")
                fuori.append(["img", m[1], pallini, float(larga[1]) if larga else 1.0])
                aperto = None
            elif m := re.match(r"\|\s*(.*?)\s*\|\s*(.*?)\s*\|$", r):
                if not (fuori and fuori[-1][0] == "kv"):
                    fuori.append(["kv", []])
                fuori[-1][1].append([m[1], m[2]])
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
            w = LARGO * blocco[3]
            return [("img", im.height * w / im.width + 2, (f, blocco[2], w))]
    if t == "codice":
        lunghe = [r for r in blocco[1] if len(r) > COLS - 2]
        if lunghe:
            raise SystemExit(f"codice più largo della pagina ({COLS - 2}): {lunghe[0]}")
        return [("t", LH, ("  " + r, "M")) for r in blocco[1]]
    if t in ("tabella", "kv"):  # kv: due colonne, senza intestazione
        celle = blocco[1]
        largo = [min(38, max(len(r[i]) for r in celle)) + 2 for i in range(len(celle[0]) - 1)]
        if t == "kv":
            largo = [max(20, largo[0])]
        largo.append(COLS - sum(largo))
        if largo[-1] < 14:
            raise SystemExit(f"tabella troppo larga: {celle[0]}")
        fuori = []
        for k, r in enumerate(celle):
            a_capo = [textwrap.wrap(x, w - (i < len(largo) - 1) * 2, break_on_hyphens=False) or [""]
                      for i, (x, w) in enumerate(zip(r, largo))]
            for i in range(max(map(len, a_capo))):
                x = "".join((v[i] if i < len(v) else "").ljust(w) for v, w in zip(a_capo, largo))
                fuori.append(("t", LH, (x.rstrip(), "MB" if t == "tabella" and k == 0 else "M")))
        return fuori
    stile = {"width": COLS, "break_long_words": False, "break_on_hyphens": False}
    if t == "li":
        r = textwrap.wrap(blocco[1], initial_indent="- ", subsequent_indent="  ", **stile)
    elif t == "num":
        r = textwrap.wrap(blocco[2], initial_indent=blocco[1] + " ",
                          subsequent_indent=" " * (len(blocco[1]) + 1), **stile)
    else:
        r = textwrap.wrap(blocco[1], **stile)
    return [("t", LH, (x, "MB" if t == "warn" else "M")) for x in r]


def gruppi(tutti, cartelle):
    """Ciò che sta insieme sulla stessa pagina: un titolo con ciò che lo segue,
    una frase che finisce con i due punti con il suo elenco o codice, una figura
    con la sua legenda, una tabella, un paragrafo."""
    fuori, incolla, figura, stretta = [], False, False, False
    for b in tutti:
        t = b[0]
        r = righe(b, cartelle)
        if t in ("vuoto", "pagina"):
            if incolla or figura and t == "vuoto":
                fuori[-1] += r
            else:
                fuori.append(r)
            continue
        didascalia = stretta and t == "p"  # sotto una figura stretta, la sua didascalia
        stretta = t == "img" and b[3] < 1 or didascalia
        if fuori and (incolla or didascalia or figura and t == "num"):
            fuori[-1] += r
        else:
            fuori.append(r)
        figura = t == "img" or didascalia or figura and t == "num"
        incolla = t in ("h", "h2") or t == "p" and b[1].endswith(":")
    return fuori


def impagina(tutti, cartelle):
    alto = H - MT - 14
    pagine, y = [[]], alto
    for g in gruppi(tutti, cartelle):
        serve = sum(h for k, h, _ in g if k != "gap") + sum(h for k, h, _ in g[:-1] if k == "gap")
        intero = serve < alto - MB - 10
        if intero and y - serve < MB + 10 and pagine[-1]:
            pagine.append([])
            y = alto
        for k, h, d in g:
            if k == "gap":
                y -= h if pagine[-1] else 0
                continue
            if k == "pagina" or y - h < MB + 10:
                if pagine[-1]:
                    pagine.append([])
                y = alto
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
        coda = f" {LINGUE[m['lingua']][1]} {n:>2}"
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
    c.drawRightString(W - MX, H - 36, LINGUE[m["lingua"]][0])
    riga_tratteggiata(c, MX, H - 52, W - MX)
    riga_tratteggiata(c, MX, 40, W - MX)
    c.setFillColorRGB(*NERO)
    c.setFont("M", 8)
    c.drawString(MX, 28, m["firma"])
    c.drawRightString(W - MX, 28, f"{LINGUE[m['lingua']][1]} {n}/{totale}")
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
            f, pallini, w = d
            x0 = MX + (LARGO - w) / 2
            with Image.open(f) as im:
                h = im.height * w / im.width
                # 300 punti per pollice bastano: di più pesa soltanto
                largo = min(im.width, round(w / 72 * 300))
                im = im.convert("RGB").resize((largo, round(largo * h / w)), Image.LANCZOS)
            c.drawImage(ImageReader(im), x0, y - h, w, h)
            c.setStrokeColorRGB(*NERO)
            c.setLineWidth(0.6)
            c.rect(x0, y - h, w, h, stroke=1, fill=0)
            for num, fx, fy in pallini:
                px, py = x0 + fx * w, y - fy * h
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
        tutti += blocchi(riempi((qui / f).read_text(), o.dati, f, m["lingua"]), f)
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
