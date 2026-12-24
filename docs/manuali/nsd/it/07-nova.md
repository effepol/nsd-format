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
| `contourUnderlayIds` | I sottopunti a contorno dell'intero gruppo, in ordine di cucitura. Per ora gli stessi `id` stanno anche in `linkIds` |
| `start`, `end` | Dove comincia e finisce il gruppo |
| `underlay` | `perPart`: ogni pezzo con il suo sottopunto. `first`: prima tutti i sottopunti |

Un programma che non conosce i gruppi cuce i pezzi, che sono satin come gli altri, e
conserva `splitGroups`.

## 7.2 Le ottimizzazioni

L'ordine in cui si disegna è di rado il migliore per cucire. In NOVAstitch Designer «Ottimizza»
cerca un percorso migliore in un disegno già finito: dove comincia e finisce ogni pezzo, in
che ordine si seguono, e dove il filo può passare sotto ciò che si cuce dopo invece di essere
tagliato. Lavora sul percorso, non sull'aspetto: le forme restano quelle disegnate.

Può lavorare su un gruppo o una scritta, su una selezione, su tutti gli oggetti di un filo, o
sul disegno intero. Una colonna di satin si può cucire in più visite, se così il filo passa e
ritorna senza un taglio.

Decide sempre la persona:

- le partenze e gli arrivi messi a mano si possono tenere, oppure il programma chiede;
- si può dire che un oggetto viene prima o dopo un altro, o primo o ultimo nel suo colore (`nova.order`);
- l'ordine dei colori resta, a meno che la persona permetta di cambiarlo;
- punto steso e punto triplo si possono lasciare fuori.

Il risultato si scrive nel file come oggetti normali, nel loro nuovo ordine: un altro programma
cuce il disegno ottimizzato senza sapere niente dell'ottimizzatore. Accanto, per chi vuole
tornare indietro o rifarlo, `optimizations` conserva:

| `level`, `objectIds` | Che cosa è stato ottimizzato, e gli oggetti che ne sono usciti |
| `params`, `thresholds` | I valori con cui è stato fatto |
| `algorithm` | La versione dell'ottimizzatore |
| `fabric` | Il tessuto per cui è stato fatto. Se cambia, un programma PUÒ proporre di ottimizzare di nuovo |
| `before` | La sequenza com'era prima, per annullare l'ottimizzazione anche dopo aver salvato |

`optimizer` contiene le impostazioni correnti, che si possono salvare anche come preset
(capitolo 8). Lo standard descrive i dati, non il metodo: un altro programma può usare un
ottimizzatore suo.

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
