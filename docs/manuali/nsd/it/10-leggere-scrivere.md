# 10. LEGGERE E SCRIVERE UN .NSD

## 10.1 Scrivere

(1) `version: 1` e `nova` con `schemaVersion: 1` e `app`.
(2) I fili, con `id` unici e colori `#rrggbb`.
(3) Telaio in mm e tessuto.
(4) Gli oggetti in ordine di cucitura, ognuno con `id`, filo, percorsi e `stitch`.
(5) Numeri con al massimo 6 decimali, JSON indentato, UTF-8.
(6) Validare contro `schema/nsd.schema.json`.

## 10.2 Leggere

(1) `content`: se non è un disegno, fermarsi qui.
(2) `nova.schemaVersion`: se è più alta della propria, sola lettura.
(3) Tenere da parte il JSON originale: serve a riscrivere ciò che non si conosce.
(4) Leggere fili, telaio, oggetti. Un campo che manca vale il suo predefinito.
(5) Un tipo di punto o un parametro che non si sa rifare si conserva, e si dice all'utente.

Un programma senza motore di cucitura può comunque mostrare forme, colori, ordine e dati
di produzione.

## 10.3 Riscrivere

Si modifica il JSON letto, non se ne genera uno nuovo: è il modo più semplice per non
perdere niente. Una prova che conviene avere: aprire un file con campi inventati a ogni
livello, salvarlo senza toccare nulla, confrontare.

## 10.4 Validare

Gli schemi sono due, JSON Schema 2020-12: `nsd.schema.json` è l'ingresso e fa riferimento a
`core.schema.json`. In Python:

```
import json
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

schemi = [json.load(open(f"schema/{n}.schema.json")) for n in ("nsd", "core")]
registro = Registry().with_resources(
    (s["$id"], Resource.from_contents(s)) for s in schemi)
prova = Draft202012Validator(schemi[0], registry=registro)
for e in prova.iter_errors(json.load(open("disegno.nsd"))):
    print(e.json_path, e.message)
```

In Node va bene Ajv per la 2020-12, caricando tutti e due gli schemi. Nel repository,
`python3 tools/validate.py` controlla schemi ed esempi.

Lo schema controlla la forma dei dati. Non controlla che il filo di un oggetto esista,
che gli `id` siano unici o che i due binari di un satin abbiano gli stessi nodi: lo fa chi
legge.
