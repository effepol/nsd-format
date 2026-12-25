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
cerca la strada del filo in un disegno finito: dove comincia e finisce ogni pezzo, in che
ordine si seguono, e dove il filo può passare sotto ciò che si cuce dopo invece di essere
tagliato.

Lavora sul percorso, non sull'aspetto. Forme, tipi di punto, densità e colori restano come
sono, e così l'ordine dei colori. Può aggiungere passaggi a punto dritto che restano nascosti
e, a volte, un satin rado sopra una colonna già cucita. Una colonna di satin si può cucire in
più visite, se così il filo passa e ritorna senza un taglio.

Confronta il risultato con il disegno di partenza, in quest'ordine. Decide la prima voce
diversa; se non migliora niente, il disegno resta com'era:

(1) filo che passa sopra il già cucito per più di 1 mm;
(2) filo in vista sopra il riempimento di un altro colore;
(3) tagli;
(4) salti senza taglio;
(5) filo in vista;
(6) satin rado;
(7) piccoli tratti ammessi sopra il cucito;
(8) viaggio a filo tagliato.

Conviene a disegno finito, soprattutto con scritte e molte colonne vicine. Se l'ordine fatto a
mano è voluto, si bloccano gli oggetti: quelli bloccati non si toccano. Degli altri si
scelgono di nuovo partenze e arrivi, anche quelli messi a mano. I riempimenti diversi dal
tatami restano dove sono; punto steso e triplo si possono lasciare fuori.

«De-ottimizza» riporta la sequenza di prima, anche dopo aver salvato e riaperto il file. Le
modifiche fatte dopo l'ottimizzazione si perdono, gli oggetti aggiunti dopo restano.

![](../figure/auto-trasporti/auto-trasporti-prima-dopo.png "larga:0.6")

«Ottimizza disegno»: da 14 rasafili a 1 (l'ultimo), da 92,5 mm di spostamenti a filo tagliato
a 0; il filo in vista passa da 11,5 a 16,5 mm, il prezzo dei passaggi nascosti.

Font AGS Garamond, OFL 1.1. I due disegni, `.nsd` e `.dst`, sono in
`docs/manuali/nsd/figure/auto-trasporti/`.

## 7.3 Che cosa resta nel file di un'ottimizzazione

Il risultato si scrive come oggetti, nel loro nuovo ordine. Chi li cuce deve capire due campi:
`visitOf`, la colonna di satin di cui l'oggetto è una visita, e `span`, il tratto di colonna da
cucire. Ignorandoli si cucirebbe la colonna intera a ogni visita.

Accanto agli oggetti, `optimizations` conserva quello che serve per tornare indietro o rifare:

| `level`, `objectIds` | Che cosa è stato ottimizzato, e gli oggetti che ne sono usciti |
| `params`, `thresholds` | I valori con cui è stato fatto |
| `algorithm` | La versione dell'ottimizzatore |
| `fabric` | Il tessuto per cui è stato fatto. Se cambia, un programma PUÒ proporre di ottimizzare di nuovo |
| `before` | La sequenza com'era prima |

`optimizer` contiene le impostazioni correnti, che si possono salvare anche come preset
(capitolo 8).

Il formato dice più di quello che NOVAstitch Designer fa oggi. Il programma ottimizza il
disegno intero; il formato prevede anche un gruppo, una selezione o un filo. Ha campi per
tenere partenze e arrivi messi a mano (`manualSE`), per lasciar cambiare l'ordine dei colori
(`colorOrder`) e per mettere un oggetto prima o dopo un altro (`nova.order`), che il programma
non applica ancora. Lo standard descrive i dati, non il metodo: un altro programma può usare
un ottimizzatore suo.

## 7.4 Le guide

```
"guides": [ { "axis": "x", "at": 50 }, { "axis": "y", "at": 32.5 } ]
```

`axis: "x"` è una guida verticale a quella x, `axis: "y"` una orizzontale. Non si cuciono e
non si spostano se cambia il telaio.

## 7.5 In un oggetto

| `edited` | I parametri cambiati a mano: un preset non li sovrascrive |
| `stitchPreset` | Il preset da cui viene il punto, con `id` e `rev` |
| `varietyPreset` | La varietà scelta |
| `order` | Vincoli di ordine per l'ottimizzatore: prima di, dopo di |
