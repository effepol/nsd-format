# 8. LIMITI E DIFETTI APERTI

## 8.1 Che cosa non fa

- Motivi, meandri e punti a caso non diventano riempimenti con il loro metodo. Se non c'è un tipo vicino restano punto steso o `manual`.
- Le paillettes non hanno ancora un posto nel formato: restano annotate nell'estensione.
- Uno stop voluto e un cambio colore nel DST sono lo stesso comando. Il motore scrive sempre un cambio colore.
- Il tessuto non è nel file: l'`.nsd` dice cotone e filo 40, che non cambiano la densità.
- I tagli sono più dell'originale, per scelta (capitolo 2).

## 8.2 Difetti noti

| Difetto | Causa |
|---|---|
| Satin piccoli e radi sotto soglia nel banco | Bastano poche righe sfasate per perdere area |
| Punta tronca di 0,8 mm negli angoli `mitred` a 120° | Le ultime passate, corte, sono prese per l'inizio di un tragitto |
| Lettere M e H a passate rade (018) | I binari della V centrale escono dal filo di 2-3 mm |
| Tatami incrociato in un rettangolo di 12 mm | Le righe di sottopunto parallele alla copertura si mescolano a lei |
| `circular` in una sagoma allungata esce `contour` | I due metodi cuciti sono quasi uguali; vale anche per `contour` e `spiral` in una sagoma convessa |
| Il contorno di una spirale sporge di 5,1 mm (019) | La curva si confronta con la sagoma solo sui nodi e non in mezzo: 173 mm di filo in più |
| 40 mm di filo in vista dopo una linea (019) | Il `join` parte dal capo sbagliato: due errori in come viene scelto |
| 601 cambia se i punti si spostano di 0,1 mm in modo non uniforme, come fanno le conversioni di altri programmi | Alcuni oggetti stanno proprio sul filo di una soglia; quale, è ancora da trovare |
| Il cappuccio della schiuma cucito attaccato alla colonna | Non è un oggetto a sé, e la regola cerca quello |
| Una maniglia più lunga del suo tratto (605, traversa della A) | Il binario supera l'ultimo nodo e torna indietro: si vede come una puntina |

L'elenco aggiornato è nel contratto, §6. Chi trova un file che esce male può aprire una
issue sul repository: servono il file, se è pubblicabile, e che cosa ci si aspettava.
