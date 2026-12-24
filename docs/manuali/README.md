# Manuali

Due manuali PDF in italiano, generati da questa cartella:

- `time-machine/`: «Time Machine: dal DST all'NSD», il motore di riconoscimento;
- `nsd/`: «Il formato NSD». Se il manuale e `SPEC.md` non coincidono, vale `SPEC.md`.

Stato: prova di stile. I capitoli mancano ancora, e così il job del CI.

| Cosa | Dove |
|---|---|
| Testo | un file Markdown per capitolo; gli elementi ammessi sono in `scripts/genera.py` |
| Numeri | mai a mano: `{{605.tagli_dopo}}` si legge dalle misure fatte durante la costruzione |
| Immagini | `scripts/terna.py` (DST prima, NSD, DST dopo), `scripts/versioni.py`, `scripts/logo.py` |
| Versioni del motore e CLI | `versioni.json`: commit e SHA-256 fissati |

Servono Python con `reportlab`, `pillow`, `cairocffi`, `numpy`, `opencv-python-headless` e
`pyembroidery`, e i caratteri Liberation Mono e FreeMono. Tutto ciò che si costruisce va in
`_costruito/`, fuori da git.

```sh
mkdir -p _costruito/immagini
python3 scripts/logo.py _costruito/logo.png
python3 scripts/terna.py <dst2nsd> <novastitch> _costruito/immagini 605 "lettere=48.6,52.25,78.6,63.4"
python3 scripts/versioni.py _costruito/immagini 605 M2=<dst2nsd> M3=<dst2nsd> M3B=<dst2nsd> M4=<dst2nsd>
python3 scripts/genera.py time-machine/manuale.json _costruito/time-machine.pdf \
  --dati _costruito/immagini --versione "motore 0.4.0"
```

Testi CC BY 4.0, script MIT, come il resto del repository.
