# File PES e JEF di prova

| Cartella | Da dove vengono | Licenza |
|---|---|---|
| `pyembroidery/` | 9 DST di `../dst/`, convertiti con pyembroidery 1.5.1 | MIT (come i DST) |
| `novastitch/` | Gli stessi 9 DST, convertiti con `novastitch convert` (NOVAstitch Designer, release `cli-v0.7.0-ottimizza.2`) | MIT (come i DST) |
| `originali/` | Campioni di EmbroidePy/samples, presi da embroidery-ksy (commit `6e7c33e`) | MIT, vedi `NOTICE` |

**Rifare i file convertiti:**

```sh
pip install pyembroidery==1.5.1
python3 converti.py --novastitch /percorso/novastitch          # li riscrive
python3 converti.py --novastitch /percorso/novastitch --check  # li confronta
```

La data nei JEF è fissa. pyembroidery inventa i colori dei DST che non ne hanno: il seme è fisso.

**Originali**, programma che li ha scritti:

| File | Programma |
|---|---|
| `random1-brother-v1.pes` … `v6.pes` | Brother PE-Design |
| `random1-premier-v10.pes`, `random1-premier.pec`, `random1-premier.jef` | Premier+ (VSM) |
| `random1-ew.pec` | «ew» nel nome del campione; programma non dichiarato |
| `spiralbox-wilcom.PEC` | Wilcom |
| `random1-janome.jef`, `spiralbox-janome.jef` | Programma Janome |
| `random1-me.jef+` | Wings My Editor |

Sono due disegni soli, «random1» (30 punti, 10 colori) e «spiralbox» (un quadrato e le sue copie ruotate): gli stessi dei DST 023–026.
