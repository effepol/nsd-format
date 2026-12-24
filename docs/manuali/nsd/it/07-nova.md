# 7. IL BLOCCO NOVA

`nova` contiene i dati dello standard che non sono forma né punto.

| `schemaVersion` | Versione del modello dei dati. Obbligatorio, oggi 1 (capitolo 9) |
| `app` | Nome e versione del programma che ha scritto il file |
| `hoopRef`, `hoopKind` | Il telaio scelto dalla lista; `flat` o `cap` |
| `fabricPreset` | Il preset di tessuto applicato |
| `splitGroups` | I gruppi «Dividi e dirigi» |
| `optimizer`, `optimizations` | Impostazioni dell'ottimizzatore, e che cosa ha ottimizzato |
| `guides` | Le guide dei righelli |
| `mode`, `edit`, `patchGroups`, `lesson` | Dati dell'editor |
| `ext` | Dati di altri programmi (capitolo 9) |

Chi non usa un campo lo conserva. La cucitura non dipende da `nova`: gli oggetti hanno già
tutto quello che serve.

## 7.1 I gruppi «Dividi e dirigi»

Una lettera in satin è fatta di più colonne. Nel file le colonne sono oggetti normali, con
lo stesso `group`. Il gruppo ricorda da quale sagoma vengono e come è stata divisa, così
la si può ridividere.

![](nsd-gruppo.png "1:0.016,0.05 2:0.352,0.05 3:0.689,0.05")

(1) `source`, la sagoma con il suo buco. In rosso i tagli (`cuts`), in arancio la sovrapposizione in punta (`laps`), in blu le linee di direzione (`rungs`).
(2) I pezzi: tre satin.
(3) Cucito.

| Campo | Che cosa dice |
|---|---|
| `id` | Il gruppo dei pezzi |
| `source` | La sagoma prima della divisione, con i buchi |
| `cuts` | Linee di taglio, con i capi sul contorno |
| `rungs` | Linee di direzione, con i capi sul contorno |
| `laps` | Angoli in cui le gambe si sovrappongono invece di tagliarsi |
| `overlap` | Quanto i pezzi si sovrappongono ai tagli, in mm |
| `stitch` | I parametri del satin, per tutti i pezzi |
| `pieceIds`, `linkIds` | Gli oggetti che sono pezzi, e quelli che sono passaggi |
| `start`, `end` | Dove comincia e finisce il gruppo |
| `underlay` | `perPart`: ogni pezzo con il suo sottopunto. `first`: prima tutti i sottopunti |

Un programma che non conosce i gruppi cuce i pezzi, che sono satin come gli altri, e
conserva `splitGroups`.

## 7.2 Le ottimizzazioni

`optimizations` dice quali oggetti ha riordinato l'ottimizzatore, con quali valori e per
quale tessuto. Se il tessuto cambia, un programma PUÒ proporre di ottimizzare di nuovo. È
solo un'informazione: il ricamo non cambia.

## 7.3 Le guide

```
"guides": [ { "axis": "x", "at": 50 }, { "axis": "y", "at": 32.5 } ]
```

`axis: "x"` è una guida verticale a quella x, `axis: "y"` una orizzontale. Non si cuciono e
non si spostano se cambia il telaio.

## 7.4 In un oggetto

| `edited` | I parametri cambiati a mano: un preset non li sovrascrive |
| `stitchPreset` | Il preset da cui viene il punto, con `id` e `rev` |
| `varietyPreset` | La varietà scelta |
| `order` | Vincoli di ordine per l'ottimizzatore: prima di, dopo di |
