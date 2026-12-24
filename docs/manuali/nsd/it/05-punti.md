# 5. I TIPI DI PUNTO

| `running` | Punto steso lungo il percorso |
| `satin` | Colonna di satin |
| `fill` | Riempimento di un'area |
| `applique` | Sequenza di appliqué |
| `layered3d` | Satin tridimensionale a strati |
| `manual` | Ogni nodo è una penetrazione |
| `none` | La forma si vede ma non si cuce |

Qui ci sono i parametri che si usano di più. Tutti gli altri, con unità, limiti e
predefiniti, sono in `schema/core.schema.json`.

## 5.1 running, punto steso

| Campo | Predefinito | Che cosa dice |
|---|---|---|
| `length` | {{schema.RunningParams.length}} mm | Lunghezza del punto |
| `repeats` | {{schema.RunningParams.repeats}} | Passate lungo il percorso; 2 è andata e ritorno |
| `beanRepeats` | {{schema.RunningParams.beanRepeats}} | Ripetizioni in più di ogni punto; 2 è il punto triplo |
| `lengthPattern` | - | Più lunghezze usate a turno |
| `zigzag`, `stem`, `motif`, `ripple` | - | Varianti, ognuna con i suoi parametri |

## 5.2 satin

La colonna si dà in due modi:

- due percorsi, i binari: hanno lo stesso numero di nodi, e ogni coppia è una linea di direzione;
- un percorso, la linea di mezzo, con `width`.

| Campo | Predefinito | Che cosa dice |
|---|---|---|
| `spacing` | {{schema.SatinParams.spacing}} mm | Distanza tra uno zigzag e l'altro |
| `width` | {{schema.SatinParams.width}} mm | Larghezza, solo con la linea di mezzo |
| `maxStitchLength` | {{schema.SatinParams.maxStitchLength}} | Oltre questa lunghezza il punto si spezza; 0 mai |
| `centerWalk` | sì | Sottopunto centrale |
| `contourUnderlay` | no | Sottopunto lungo i bordi |
| `zigzagUnderlay` | no | Sottopunto a zigzag |
| `underlayAuto` | no | Sottopunto scelto dal programma: gli interruttori qui sopra non contano |
| `pullComp`, `pullCompPct` | {{schema.SatinParams.pullComp}} | Compensazione in larghezza, in mm e in percentuale |
| `method` | `satin` | Anche `eStitch`, `sStitch`, `zigzag` |
| `cornerStyle` | - | Stile degli angoli |
| `foam` | - | Satin su schiuma |

Se `centerWalk` manca, vale sì: un satin senza sottopunto va scritto con `centerWalk: false`.

## 5.3 Gli angoli del satin

![](nsd-angoli.png "1:0.012,0.035 2:0.262,0.035 3:0.512,0.035 4:0.762,0.035")

(1) `normal`: i punti girano attorno all'angolo.
(2) `mitred`: le due gambe si tagliano sulla diagonale.
(3) `capped`: una gamba passa sopra la fine dell'altra.
(4) `overlap`: le due gambe si sovrappongono.

`cornerStyle` vale per tutti gli spigoli del satin, cioè le svolte da 30° in su. Un angolo
diverso dagli altri lo dice il suo nodo, con `corner`, che può valere anche `free`: linee
disegnate a mano. Un file senza `cornerStyle` è di prima che il campo esistesse: lo stile
si ricava dalle linee.

## 5.4 fill, riempimento

| Campo | Predefinito | Che cosa dice |
|---|---|---|
| `method` | `tatami` | Il metodo, qui sotto |
| `angle` | {{schema.FillParams.angle}}° | Direzione delle righe, antioraria a schermo |
| `rowSpacing` | {{schema.FillParams.rowSpacing}} mm | Distanza tra le righe |
| `maxStitchLength` | {{schema.FillParams.maxStitchLength}} mm | Lunghezza del punto nella riga |
| `staggers` | {{schema.FillParams.staggers}} | Ogni quante righe lo sfalsamento si ripete |
| `underlay` | sì | Sottopunto a righe rade |
| `underlayAngle` | {{schema.FillParams.underlayAngle}}° | Il suo angolo, rispetto alle righe |
| `underlayEdge` | no | Un giro lungo il bordo prima del sottopunto |
| `underlayCross` | no | Due passate di sottopunto incrociate |
| `underpath` | sì | I passaggi interni stanno dentro la sagoma; se no, lungo il contorno |
| `expand` | {{schema.FillParams.expand}} mm | Allarga la sagoma, per sovrapporla ai vicini |

![](nsd-metodi.png "1:0.012,0.02 2:0.262,0.02 3:0.512,0.02 4:0.762,0.02 5:0.012,0.52 6:0.262,0.52 7:0.512,0.52 8:0.762,0.52")

(1) `tatami` (2) `contour` (3) `spiral` (4) `circular` (5) `radial` (6) `meander` (7) `stipple` (8) `cross`

Tatami a 0,25 mm, gli altri a 0,8 mm per far vedere il percorso. Ci sono anche `hilbert`,
`guided`, `flow`, `curved` e `tartan`.

## 5.5 applique

Un oggetto solo per tutta la sequenza: linea di posizionamento, sosta, fissaggio, sosta,
copertura. Il percorso è il bordo del tessuto da applicare.

| Campo | Predefinito | Che cosa dice |
|---|---|---|
| `tackdown` | `zigzag` | Il fissaggio, anche `run` |
| `coverWidth` | {{schema.AppliqueParams.coverWidth}} mm | Larghezza della copertura |
| `coverSpacing` | {{schema.AppliqueParams.coverSpacing}} mm | Densità della copertura |
| `stops` | sì | Le soste della macchina |
| `freeEdge` | no | Bordo libero, senza fissaggio |

## 5.6 manual

Ogni nodo è una penetrazione e il programma non tocca niente. È l'ultima risorsa: il
disegno si cuce, ma non si modifica come forma.

## 5.7 Parametri che un programma non sa rifare

Il significato di ogni parametro è quello del programma di riferimento. Un altro programma:

- DOVREBBE tradurre quelli che conosce: densità, angolo, sottopunto e compensazione ci sono dappertutto;
- PUÒ ignorare quelli che non sa rifare, e DOVREBBE dirlo a chi lo usa;
- DEVE conservarli e riscriverli com'erano.
