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
| Una spirale con un lato appena incavato (019) | La sagoma è l'inviluppo convesso, che riempie l'incavo |
| Il cappuccio della schiuma cucito attaccato alla colonna | Non è un oggetto a sé, e la regola cerca quello |
| Una maniglia più lunga del suo tratto (605, traversa della A) | Il binario supera l'ultimo nodo e torna indietro: si vede come una puntina |

L'elenco aggiornato è nel contratto, §6. Chi trova un file che esce male può aprire una
issue sul repository: servono il file, se è pubblicabile, e che cosa ci si aspettava.
