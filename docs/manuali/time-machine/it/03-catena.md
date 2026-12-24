# 3. LA CATENA IN SEI PASSI

```
file.dst -1-> stitches.json -2-> regions.json -3-> classified.json
         -4-> shapes.json   -5-> objects.json -6-> file.nsd
```

Ogni passo scrive un file intermedio. I file indicano i punti con il loro numero di record
e non li copiano, quindi un passo si può sostituire senza toccare gli altri. Ogni file
ripete l'impronta SHA-256 dell'originale: un passo rifiuta ingressi di file diversi.

![](605-catena.png "1:0.016,0.05 2:0.352,0.05 3:0.689,0.05 4:0.016,0.55 5:0.352,0.55 6:0.689,0.55")

(1) Letto: penetrazioni e fili, dal file 605.
(2) Dipinto: le regioni di filo parallelo, ognuna di un colore. In grigio il resto.
(3) Classificato: in celeste le coperture; arancio il sottopunto, viola la fermatura, grigio i collegamenti.
(4) Forma: binari e nodi.
(5) Oggetti: colonne, linee di direzione, gruppi.
(6) L'`.nsd` ricucito.

La regola generale è «prima le coperture»: si trova ciò che si vede sul tessuto, e tutto
il resto si spiega rispetto a quello.

## 3.1 Lettura

| Entra | Un DST, un PES o un JEF. Il formato si riconosce dai byte, poi dal nome. |
| Esce | `stitches.json`: ogni record in millimetri con il suo comando, i blocchi di colore, i tagli, l'intestazione. |

- Il DST non ha un comando di taglio. {{config.read.trimJumps}} salti consecutivi o più sono un taglio; uno o due sono un salto.
- Nessun record si scarta. Un file rovinato dà avvisi, non un errore.
- I tre lettori danno la stessa uscita: dal passo 2 in poi il formato d'origine non conta.

## 3.2 Pittura e regioni

| Entra | `stitches.json` |
| Esce | `regions.json`: zone di filo parallelo e fitto, con contorno, buchi, densità, direzione. |

Ogni tratto si dipinge su una griglia di {{config.coverage.cell}} mm, la risoluzione del
DST, con il filo largo {{config.coverage.threadWidth}} mm. Dodici piani di direzione, uno
ogni 15°, tengono separati i fili che si incrociano.

- Una regione è larga almeno {{config.coverage.minWidth}} mm. Causa: più stretto è una riga, non una copertura.
- La sua densità è almeno {{config.coverage.minDensity}} mm di filo per mm². Causa: nella raccolta le coperture vere partono da 4,9 e i sottopunti radi arrivano a 3,3. Una prima soglia di 1,2 trasformava i sottopunti in regioni.
- Una colonna continua finché continua il suo zigzag, anche in punta. Causa: la larghezza minima tagliava le punte dei satin veri.
- Due regioni si separano dove la direzione salta di oltre {{config.coverage.directionBreak}}°.
- Uno zigzag più rado di una copertura è un satin senza sottopunto solo se nessuno ci cuce sopra. Altrimenti è sottopunto.

## 3.3 Coperture e servizio

| Entra | `stitches.json`, `regions.json` |
| Esce | `classified.json`: per ogni gruppo di punti la classe, la confidenza e la copertura a cui appartiene. |

Prima le coperture:

- Satin: la quota di passate con penetrazioni in mezzo è sotto {{config.cover.splitShare}}.
- Satin spezzato: le passate hanno penetrazioni in mezzo, ma la direzione gira, o sono larghe uguali e senza un disegno che si ripete.
- Riempimento: direzione costante entro {{config.cover.fillAngleSpread}}° e penetrazioni sfalsate in file regolari.

Tatami e satin spezzato si distinguono da dove cadono i punti interni. Il ritorno al bordo
non basta: in tutti e due il filo può tornare a V.

Il resto è servizio, e si chiede in quest'ordine:

(1) È cucito prima di una copertura e dentro la sua area? Sottopunto di quella copertura: centrale, contorno o zigzag secondo dove corre.
(2) Sono pochi punti con almeno un ritorno, all'inizio o alla fine di un tratto (entro {{config.service.tieRadius}} mm)? Fermatura.
(3) Va per la via corta da una copertura alla seguente, o è nascosto da ciò che si cuce dopo? Collegamento.
(4) Nessuna delle tre: è un punto steso che si vede, e diventa un oggetto.

- La passata centrale insieme a contorno o zigzag è sottopunto solo se la fanno tutte le colonne di quel colore. Causa: spesso è solo un modo di spostarsi.
- Le ultime passate di un satin non sono una fermatura, anche se l'ultima è una mezza passata. Causa: nella raccolta 14 fermature inventate in 7 file.
- Appliqué e schiuma si riconoscono a parte, dalla sequenza: posizionamento, sosta, fissaggio, copertura.

## 3.4 Forma

| Entra | `stitches.json`, `classified.json` |
| Esce | `shapes.json`: contorni, binari, linee di direzione, percorsi. |

- La forma viene dall'area coperta, non dalla sequenza dei punti. I lati dritti si appoggiano alla fila delle penetrazioni. Causa: la testa di un punto obliquo sporge e fa il bordo a denti.
- Le linee di direzione sono poche. Tra una e l'altra i punti ricuciti restano entro {{config.shape.lineAngleTolerance}}° da quelli dell'originale.
- Uno spigolo troppo stretto per il punto si ricostruisce: i due lati si prolungano fino a incontrarsi. Se invece l'ago seguiva una curva, lo stondo resta.
- Un'inclinazione uguale lungo tutta la colonna è voluta e resta. Se cambia poco per volta è un effetto del programma d'origine, e i punti tornano in squadra.
- Una colonna di larghezza costante e in squadra è una linea con una larghezza, non due binari.
- Un contorno che sta entro la tolleranza da un cerchio è un cerchio, con quattro nodi.
- Se le colonne lasciano scoperta oltre una quota di {{config.shape.lostShare}} di una copertura, quella resta `manual`. Causa: un riempimento preso per satin perdeva il centro.

## 3.5 Parametri e ordine

| Entra | `stitches.json`, `classified.json`, `shapes.json` |
| Esce | `objects.json`: gli oggetti con i loro parametri, nell'ordine di cucitura. |

- La densità di un satin si misura di traverso ai punti. Causa: lungo il binario una fascia a 60° usciva con metà filo.
- Il passo di un riempimento si misura tra una riga e l'altra, non dalla densità. Causa: la densità conta anche il sottopunto.
- Conta l'ultimo pezzo cucito di un oggetto, quello che resta sopra. Causa: un avanzo di sottopunto cucito prima metteva una fascia sotto la croce invece che sopra.
- Partenza e arrivo di ogni oggetto vengono dall'originale, e così le unioni dritte e i tagli. Nella 0.4.0 il verso può ancora girare per risparmiare tagli (capitolo 2).
- Le colonne che si toccano entro {{config.groups.touch}} mm, dello stesso filo e senza taglio in mezzo, fanno un gruppo «Dividi e dirigi».
- Se l'originale cuce prima tutti i sottopunti di una lettera (almeno {{config.groups.underFirst}} dei loro punti), il gruppo lo dice con `underlay: "first"`.
- Di una varietà si scrivono i parametri solo se è riconosciuta con sicurezza. Altrimenti è «normale», e la sceglie l'utente.

## 3.6 Scrittura e perdite

| Entra | `stitches.json`, `objects.json` |
| Esce | Il file `.nsd` |

- Il telaio è quadrato, il più piccolo della serie 5, 10, 15 cm… con {{config.write.margin}} mm di agio per lato.
- Un filo per ogni blocco di colore, con il colore dell'intestazione quando c'è.
- L'origine del DST diventa `options.origin`: riesportato, il disegno parte dallo stesso punto sulla macchina.
- I dati del riconoscimento vanno nell'estensione `io.github.effepol.recognition` (capitolo 7).

Le regole complete, con i numeri di record dei casi che le hanno fatte nascere, sono nel
contratto, §2.2-2.7.
