# Manuali

Due manuali PDF, generati da questa cartella:

- `time-machine/`: «Time Machine: from DST to NSD», il motore di riconoscimento;
- `nsd/`: «The NSD format». Se il manuale e `SPEC.md` non coincidono, vale `SPEC.md`.

**Lingua: inglese** (`en/`). L'italiano (`it/`) c'è solo per questa prima revisione (Signor
Poletti, 24/12): alla prossima si cancellano le due cartelle `it/`, e la costruzione va avanti con
le sole `en/`.

Il job `manuali` del CI li costruisce: a ogni PR che li tocca, a ogni release (`engine-v…` per
il primo, `nsd-v…` per il secondo) e a ogni modifica di `main`, per la pagina web.

| Cosa | Dove |
|---|---|
| Testo | un file Markdown per capitolo; gli elementi ammessi sono in `scripts/genera.py` |
| Numeri | mai a mano: `{{605.tagli_dopo}}` si legge dalle misure fatte durante la costruzione |
| Immagini | `scripts/terna.py`, `versioni.py`, `catena.py`, `figure_nsd.py`, `logo.py` |
| Figura di «Ottimizza» | `nsd/figure/auto-trasporti/`: arriva da NOVAstitch Designer con i suoi disegni, non si rigenera. Le lettere sono di un font OFL 1.1, con la licenza accanto |
| Misure | `scripts/misure.py`: ogni versione sulla raccolta di questo commit |
| Versioni del motore e CLI | `versioni.json`: commit e SHA-256 fissati |

Una soglia si cita con `{{config.coverage.cell}}`, un predefinito dello schema con
`{{schema.SatinParams.spacing}}`. Un numero che manca ferma la costruzione.

## Costruire

Servono Rust, i caratteri Liberation Mono e FreeMono, cairo e `requisiti.txt`. Tutto ciò che si
costruisce va in `_costruito/`, fuori da git.

```sh
docs/manuali/scripts/prepara.sh /tmp/versioni
(cd engine && cargo build --release -p nsd-rec-cli --bin dst2nsd &&
 NOVASTITCH=/tmp/versioni/novastitch cargo test --release -p nsd-rec-cli \
   --test b6_b7_novastitch -- --nocapture > /tmp/banco.txt 2>&1)
python3 docs/manuali/scripts/costruisci.py --cli /tmp/versioni/novastitch \
  --motore engine/target/release/dst2nsd --versioni /tmp/versioni --banco /tmp/banco.txt
python3 docs/manuali/scripts/controlla.py   # il manuale NSD contro gli schemi
```

## Una versione nuova del motore

1. Aggiungere tappa e commit a `versioni.json`: la figura delle versioni ha un riquadro in più.
2. Aggiungere la riga alla tabella e il paragrafo in `time-machine/en/04-versions.md`, la voce alle
   legende di `05-pictures.md`.
3. Rileggere `08-limits.md` contro il §6 del contratto.

Testi CC BY 4.0, script MIT, come il resto del repository.
