# 4. GLI OGGETTI E LA FORMA

## 4.1 Percorsi e nodi

La forma è una lista di percorsi. Un percorso ha i suoi nodi ed è aperto o chiuso. Un nodo
ha il punto `p` e, se il lato è curvo, le maniglie di Bézier `i` (in arrivo) e `o` (in
partenza). Sono posizioni assolute in millimetri, non spostamenti dal nodo.

```
{ "closed": false, "nodes": [
  { "p": [83.4853, 66.5147], "o": [75.9257, 58.9551] },
  { "p": [63, 75], "i": [63, 64.3091], "o": [63, 85.6909] },
  { "p": [83.4853, 83.4853], "i": [75.9257, 91.0449] } ] }
```

Un nodo senza maniglie è uno spigolo. Due nodi di seguito senza maniglie fanno un lato
dritto. In un riempimento i percorsi interni sono buchi.

![](nsd-satin.png "1:0.016,0.045 2:0.352,0.045 3:0.689,0.045")

(1) Una C in satin: due percorsi, tre nodi ciascuno. In rosso le maniglie.
(2) I due percorsi sono i binari. Ogni coppia di nodi è una linea di direzione.
(3) Cucita.

## 4.2 I campi di un oggetto

| Campo | Serve | Che cosa dice |
|---|---|---|
| `id` | sì | Unico nel file |
| `thread` | sì | L'`id` di un filo |
| `paths` | sì | La forma |
| `stitch` | conviene | Tipo di punto e parametri (capitolo 5). Se manca: tatami |
| `name`, `visible`, `locked` | no | Per chi modifica |
| `start`, `end` | no | Dove comincia e finisce la cucitura; se mancano decide il programma |
| `trimAfter`, `stopAfter` | no | Taglio o sosta della macchina dopo l'oggetto |
| `ties`, `lock` | no | Fermature: a quali capi e di che stile |
| `link` | no | Come si passa all'oggetto seguente |
| `minJump`, `minStitch` | no | Soglie di questo oggetto al posto di quelle della macchina |
| `along` | no | Un passaggio che corre nei buchi di un altro punto steso |
| `visitOf`, `span` | no | L'oggetto cuce un tratto di un'altra colonna di satin (capitolo 7) |
| `nova` | no | Dati dello standard per l'oggetto (capitolo 7) |

## 4.3 L'ordine e i collegamenti

Il primo oggetto della lista si cuce per primo: chi viene dopo sta sopra. Non c'è un
ordine per colore separato.

- `link: "join"`: si arriva all'oggetto seguente cucendo, con punti corti, senza taglio.
- `link: "jump"`: si salta senza tagliare.
- Senza `link` decide il programma, secondo la distanza.
- `trimAfter: true`: si taglia sempre, anche se il prossimo è vicino.

## 4.4 Le fermature

`ties` dice dove: `both`, `start`, `end`, `none`. Lo stile viene da `machine`; un oggetto
che ne vuole un altro lo scrive in `lock`.
