# 7. SCRIVERE UN MOTORE

Il riferimento è `spec/recognition/CONTRATTO.md`. Qui c'è l'ordine in cui leggerlo e che
cosa serve in pratica. I percorsi sono quelli di `github.com/effepol/nsd-format`.

## 7.1 Da dove partire

(1) `SPEC.md` e `schema/`: il formato d'arrivo.
(2) Contratto §1: i formati DST, PES e JEF, campo per campo, con le varianti trovate nei file veri.
(3) Contratto §2: formati intermedi e regole. È il cuore.
(4) `spec/recognition/examples/`: un disegno minimo in ogni formato intermedio, dal DST all'`.nsd`.
(5) `engine/tests/`: la raccolta, i file di verità, i PES e i JEF.

Si può sostituire un passo solo: basta scrivere lo stesso file intermedio. Con `--from`
il motore riparte da lì.

## 7.2 I formati intermedi

| File | Schema in spec/recognition/schema | Contenuto |
|---|---|---|
| stitches.json | stitches.schema.json | Record in mm, comandi, blocchi, tagli |
| regions.json | regions.schema.json | Regioni dipinte, densità, direzione |
| classified.json | classified.schema.json | Coperture e servizio, confidenza |
| shapes.json | shapes.schema.json | Contorni, binari, linee di direzione |
| objects.json | objects.schema.json | Oggetti NSD con la loro provenienza |

Le coordinate degli intermedi partono dal primo punto del DST, con y verso il basso.
Quelle dell'`.nsd` partono dall'angolo in alto a sinistra del telaio: `transform.offset`,
nell'estensione, dice di quanto si sono spostate.

## 7.3 Le soglie

Le decisioni del motore dipendono da soglie, in `spec/recognition/config.default.json`,
divise per passo. Il contratto (§2.8, §2.9) dice a che cosa serve ognuna ed elenca le
tolleranze di calcolo rimaste nel codice. Un file con le sole soglie da cambiare si sovrappone ai valori
predefiniti:

```
{ "read": { "trimJumps": 4 }, "params": { "travelObjects": true } }
```

## 7.4 La riga di comando

```
dst2nsd disegno.dst -o disegno.nsd
dst2nsd disegno.pes -o disegno.nsd --config soglie.json --dump intermedi/
dst2nsd disegno.dst -o regioni.json --stop-after regions
dst2nsd disegno.dst -o disegno.nsd --from intermedi/shapes.json
```

| `--mode` | `recognized` (predefinito) o `commands`: solo comandi tradotti, ogni tratto `manual` |
| `--config` | Soglie da sovrapporre |
| `--dump` | Cartella per i file intermedi |
| `--stop-after` | Si ferma dopo `read`, `regions`, `classify`, `shape` o `params` |
| `--from` | Riparte da un file intermedio |
| `--force` | Sovrascrive l'uscita |
| `--validate` | Controlla l'`.nsd` contro gli schemi prima di scriverlo. Va compilato con la funzione `validate` |

Codici d'uscita: 0 riuscito, anche con avvisi; 1 uso sbagliato; 2 file illeggibile; 3
difetto interno.

## 7.5 WebAssembly

```
import init, { recognize } from "nsd-recognize-wasm";

await init();
const { nsd, warnings, summary } = recognize(bytes, "disegno.dst");
```

`bytes` è un `Uint8Array`, `nsd` il testo del file. Un terzo argomento facoltativo porta la
configurazione in JSON. `recognizeWithIntermediates` restituisce anche gli intermedi. Il
modulo è pensato per un Web Worker: niente rete, niente thread. Il pacchetto è allegato
alle release `engine-v…`.

## 7.6 L'estensione recognition

Sta in `nova.ext["io.github.effepol.recognition"]` per il documento e sotto la stessa
chiave in ogni oggetto. Un programma che non la conosce la conserva e la ignora.

| Documento | `engine`, `mode`, `source`, `config`, `hoop`, `transform`, `summary`, `warnings` |
| Oggetto | `confidence`, `recognized`, `equivalent`, `records`, `absorbed`, `approximations`, `alternatives`, `deviation` |

`records` lega ogni oggetto ai record del file d'origine: serve a mostrare i punti
originali accanto all'oggetto. Lo schema è `recognition.schema.json`.

## 7.7 Le prove

| L | Lettura |
| S, K | Tratti, regioni, coperture |
| C | Classificazione |
| F | Forma |
| P | Parametri |
| W | Scrittura |
| G, X, A | Determinismo e tempi, riga di comando, WebAssembly |
| B | Il banco (capitolo 6) |

L'elenco completo è nel contratto, §4. Un motore diverso non deve passare le prove dei
passi intermedi: quelle che contano per tutti sono W e B.
