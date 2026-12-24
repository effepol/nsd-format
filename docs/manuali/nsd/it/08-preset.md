# 8. I PRESET

Un laboratorio non ha da conservare solo disegni: ci sono i suoi telai, le impostazioni che
funzionano su un tessuto, i colori dei suoi fili, l'aspetto di un tatami. In NSD vanno nello
stesso formato dei disegni. L'estensione è la stessa, `.nsd`; `content` dice che cosa c'è
dentro.

| Contenuto | Che cosa c'è nel file |
|---|---|
| `design` | Un disegno. Vale anche per un file senza `content` |
| `presets` | Uno o più preset, di un tipo o di tipi diversi |

Un formato solo vuol dire un lettore, un validatore, una sola serie di regole per licenze,
campi sconosciuti e versioni. Un produttore di telai può pubblicare i suoi in un file; un
digitalizzatore può passare le impostazioni per un tessuto difficile; un programma può
esportare tutta la sua lista e portarla su un altro computer.

## 8.1 Un file di preset

```
{
  "version": 1, "content": "presets", "name": "Preset di prova",
  "threads": [], "objects": [],
  "presets": [
    { "type": "stitch", "id": "org.example.presets.tatami-soft", "rev": 2,
      "name": "Tatami morbido", "names": { "en": "Soft tatami" },
      "description": "Tatami aperto per tessuti leggeri.",
      "data": { "type": "fill", "method": "tatami", "rowSpacing": 0.45, "staggers": 4 } }
  ],
  "nova": { "schemaVersion": 1, "app": { "name": "Esempio", "version": "1.0" } }
}
```

`content` si guarda prima di tutto il resto, anche di `schemaVersion`. Chi non usa i
preset, o trova un valore che non conosce, NON DEVE aprire il file come disegno: dice che
cosa contiene e non lo tocca. `threads` e `objects` ci sono e sono vuoti, così un programma
più vecchio apre un disegno vuoto invece di dare errore.

Ogni preset ha una busta, uguale per tutti i tipi, e i suoi valori in `data`:

| Campo | Serve | Che cosa dice |
|---|---|---|
| `type` | sì | Che cos'è il preset, qui sotto |
| `id` | sì | Identificatore stabile: dominio rovesciato e nome per i preset di un programma, un UUID per quelli di una persona |
| `rev` | sì | Revisione, un numero che cresce a ogni modifica |
| `name`, `names` | sì, no | Il nome che si vede, e lo stesso in altre lingue |
| `data` | sì | I valori |
| `description` | no | A che cosa serve |
| `author`, `year`, `license` | no | Per questo preset sostituiscono quelli del documento |
| `origin` | no | Da dove viene in origine, solo come informazione |
| `family` | no | Solo per una varietà: sotto quale voce mostrarla |

## 8.2 I tipi

| Tipo | Che cosa contiene `data` | Applicarlo cambia |
|---|---|---|
| `stitch` | Un tipo di punto con i suoi parametri | L'oggetto |
| `variety` | Dove cadono le penetrazioni di un tatami o di un satin spezzato | L'oggetto |
| `fabric` | I parametri adatti a un tessuto | Tutto il disegno |
| `hoop` | Un telaio, anche per cappellini | Il telaio del documento |
| `threadChart` | I colori di una linea di un produttore | Niente: da lì si scelgono i colori |
| `optimizer` | Le impostazioni dell'ottimizzatore | Le impostazioni dell'ottimizzatore |

Un tipo di un altro programma ha un nome con il punto (`com.example.sequins`). Chi non lo
conosce lo dice e conserva il preset. Allo standard si possono aggiungere tipi nuovi senza
cambiare la busta.

Una regola vale per tutti: il disegno conserva i valori, non solo il nome del preset. Si cuce
uguale anche su un computer che quel preset non ce l'ha.

## 8.3 stitch, il punto

Un tipo di punto con i parametri che vuole decidere, e solo quelli. Applicarlo lascia come
sono gli altri, e quelli in `nova.edited` dell'oggetto, cambiati a mano. L'oggetto lo
registra in `nova.stitchPreset`.

```
{ "type": "satin", "spacing": 0.38, "contourUnderlay": true, "zigzagUnderlay": false }
```

## 8.4 variety, la varietà

Una varietà cambia solo dove scende l'ago: stessa sagoma, stessa densità, un'altra superficie.

![](nsd-varieta.png "1:0.012,0.03 2:0.345,0.03 3:0.68,0.03 4:0.012,0.535 5:0.345,0.535 6:0.68,0.535")

(1) Tatami senza varietà, punti da 4 mm.
(2) `"offsetPattern": [0, 0.5]`: una riga sì e una no sfalsata di mezzo punto, cioè mattoni.
(3) `"lengthPattern": [4, 2]`: un punto lungo e uno corto, a turno.
(4) `"lengthRange": [2, 4]` con `"offsetRange": [0, 1]`: lunghezze e sfalsamenti a caso, nessuna riga che si vede.
(5) Satin spezzato a 4 mm, senza varietà.
(6) `"splitOffsetPattern": [0, 0.25, 0.5, 0.75]`: gli spezzamenti scalano attraverso la colonna.

| Tatami | `lengthPattern`, `offsetPattern`, `lengthRange`, `offsetRange`, `carve` |
| Satin | `splitLengthPattern`, `splitOffsetPattern`, `splitLengthRange`, `splitOffsetRange` |

Applicare una varietà sostituisce tutto il gruppo di campi, anche quelli modificati a mano,
perché la scelta si fa in quel momento. Una varietà può impostare anche `maxStitchLength` e, con
un motivo inciso, `carveSize`; se non lo fa, l'oggetto tiene i suoi. Densità, compensazione e
sottopunto restano com'erano. Quelle a caso dipendono da un seme, quindi lo stesso file si cuce
sempre uguale.

I campi che cambia si aggiungono a `nova.edited` dell'oggetto, così un preset di tessuto li
lascia stare, e `nova.varietyPreset` registra quale varietà era.

`family` dice solo sotto quale voce mostrarla: `plain`, `weave`, `lines`, `geometric`,
`animal`, `stone`, `plant`, `elements`, `metal`, `edge`, `figure`. Un valore sconosciuto vale
come nessuna famiglia. «Normale» non è un preset: è il gruppo vuoto.

## 8.5 hoop, il telaio

![](nsd-telai.png "1:0.016,0.05 2:0.352,0.05 3:0.689,0.05")

(1) 130 × 180, angoli dritti.
(2) 200 × 140, stondato: il tratteggio è la misura esterna.
(3) 130 × 60, per cappellini.

```
{ "name": "Rounded hoop 200 × 140", "width": 200, "height": 140,
  "cornerRadius": 20, "outer": { "width": 240, "height": 180 } }
```

`width` e `height` sono l'area che la macchina può cucire, non la cornice. `kind: "cap"`
indica un telaio per cappellini, che cambia ordine di cucitura e compensazione. `brand` e
`code` identificano il telaio del produttore. Applicare il preset scrive `hoop` del documento,
`nova.hoopKind` e `nova.hoopRef`.

## 8.6 fabric, il tessuto

Quello che un digitalizzatore regola quando cambia il tessuto, in un posto solo:

```
{ "base": "cap", "elastic": false,
  "overlap": { "flat": 0.4, "cap": 0.4 },
  "satin": { "pullComp": 0, "contourInset": 0.5 },
  "fill": { "pullComp": 0, "underlay": true, "underlayAngle": 90 },
  "satinContourFrom": 2, "limits": { "minSpacingRatio": 0.75 },
  "stabilizer": { "type": "tear-away", "weight": "medium" },
  "topping": "none", "needlePoint": "normal" }
```

| `base` | Il tipo di tessuto da cui parte il programma: il `fabric` del documento |
| `elastic` | Un tessuto elastico, con i suoi avvisi |
| `overlap` | Quanto si sovrappongono i riempimenti vicini, su telaio piano e su cappellino |
| `satin`, `fill`, `running` | I parametri che il preset decide per ogni tipo |
| `satinContourFrom` | La larghezza del satin da cui si usa il sottopunto a contorno |
| `limits` | Le soglie degli avvisi |
| `stabilizer`, `topping`, `needlePoint` | Che cosa va sotto e sopra il tessuto, e la punta dell'ago |
| `info` | Note per l'operatore, in più lingue |

Applicarlo mette i parametri negli oggetti, tranne quelli modificati a mano, e registra
`nova.fabricPreset` con la sua `rev`. Quando arriva una revisione più nuova, il programma può
proporre i valori nuovi.

## 8.7 threadChart, la cartella colori

Un preset è una cartella: una linea di un produttore, con tutti i suoi colori in ordine.

```
{ "brand": "Example", "series": "Rayon", "threads": [
  { "name": "White", "color": "#f4f4f0", "code": "0010" },
  { "name": "Red", "color": "#c4161c", "code": "0147", "lab": [42.1, 62.3, 42.9] } ] }
```

`color` è come appare a schermo; `lab` è il colore misurato sulla bobina. Scegliere un colore
copia nel filo del disegno `color`, `name` e `code`. Il `brand` del filo diventa il nome del
preset, qui `"Example Rayon"`: non il `brand` della cartella, e mai uno dei suoi `names`, così
il filo dice la stessa cosa in ogni lingua. Il `weight` non si tocca. Il disegno non resta
legato alla cartella: se la cartella cambia, il disegno no.

## 8.8 optimizer, l'ottimizzatore

Le impostazioni del capitolo 7.2: quali passaggi si possono nascondere, la lunghezza dei loro
punti, che cosa si può riordinare. Un programma DOVREBBE scrivere tutti i valori, anche i
predefiniti: così il preset dice la stessa cosa anche se i predefiniti del programma cambiano.

```
{ "optimizeRuns": false, "hiddenAlongLines": true, "hiddenAlongOtherLines": false }
```

## 8.9 Installare un preset: c'è già?

Il nome è per le persone. Un preset si riconosce da `id`, `rev` e dall'impronta di `data`
(SHA-256 in forma canonica), che il programma calcola e non scrive.

| Stesso `id`, stessa impronta | C'è già |
| Stesso `id`, altra `rev` | Un'altra versione: si chiede se aggiornare |
| Altro `id`, stessa impronta | C'è già con un altro nome |
| Altro `id`, stesso nome | Si chiede se cambiare nome o sovrascrivere |

I preset di base di un programma li decide il programma, dai propri `id`: un file non può
bloccare un nome né sostituire un preset di base. Per cambiarne uno se ne fa una copia, con un
`id` nuovo.

Se `data` contiene parametri che il programma non conosce, DOVREBBE installare quelli che
conosce e dire che cosa ha lasciato fuori, invece di rifiutare il preset.

## 8.10 Preset dentro un disegno: quale vince

Un disegno può portare con sé copie dei preset a cui si riferisce, così chi lo riceve ha anche
quelli. Resta un disegno: decide `content`. Aprirlo non installa niente; il programma PUÒ
proporre di aggiungere i preset alla lista della persona.

Vincono sempre i valori scritti nel disegno. Un preset cambia qualcosa solo se una persona lo
applica. Per ritrovarne uno citato si cerca per `id`, in quest'ordine: nel disegno, nella
lista della persona, tra quelli di base. Se non si trova, il disegno resta com'è e il
riferimento anche.
