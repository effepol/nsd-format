# 2. TRADURRE, NON COPIARE

La traduzione perde per definizione. Un `.nsd` che rifà ogni punto dove cadeva, ma non
dice che cosa sono quei punti, non serve a niente: è un altro DST.

## 2.1 Che cosa conta, in ordine

(1) Il tipo giusto di ogni parte: copertura, sottopunto, fermatura, collegamento.
(2) I parametri: angolo, distanza delle righe, densità, tipo di sottopunto e di fermatura.
(3) La forma: pochi nodi, spigoli netti, poche linee di direzione.
(4) La vicinanza dei punti ricuciti a quelli d'origine.

Nel dubbio vince il punto più alto della lista. Per questo gli spigoli arrotondati dal
programma d'origine vengono ricostruiti, e un anello di riempimento che l'ago ha cucito
come poligono torna un cerchio.

## 2.2 Il motore dice che cosa c'è, non come applicarlo

Fermature e sottopunti sono parte della sagoma a cui appartengono. Il motore scrive quale
fermatura c'è e quale tipo di sottopunto. Grandezza, orientamento, passo e rientro li
decide il programma che cuce, con le sue regole e per il tessuto scelto.

- Nel file non ci sono scale, lunghezze o rientri di fermature e sottopunti.
- Non ci sono oggetti di passaggio. Un collegamento è un `join` (un punto dritto e nascosto) o un taglio.
- La compensazione è 0, perché è già dentro la forma ricavata dai punti. I parametri sono segnati come modificati a mano, così un preset di tessuto non la conta due volte.

Il prezzo è qualche taglio in più rispetto all'originale: {{raccolta.tagli_prima}} ->
{{raccolta.tagli}} su {{raccolta.b8_file}} file. È stata una scelta: un `.nsd` pulito si
ottimizza dopo, uno pieno di passaggi va prima ripulito.

## 2.3 Le perdite si dichiarano

Ogni oggetto porta con sé da quali punti viene, che cosa è stato riconosciuto e che cosa
è stato approssimato, con un codice stabile e la misura. Un esempio, dall'asta di una A:

```
"recognized": "satin",  "equivalent": "satin+centerWalk",  "confidence": 0.65,
"records": [[223, 223], [254, 255], [310, 358], [369, 369]],
"approximations": [
  { "code": "compensation.inShape", "detail": "Binari ricavati dalle penetrazioni…" },
  { "code": "shape.simplified", "detail": "Forma semplificata: scarto massimo 0.361 mm…" }
]
```

L'elenco dei codici è nel contratto, §2.7.
