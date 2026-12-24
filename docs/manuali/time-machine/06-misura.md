# 6. COME SI MISURA

Un oggetto riconosciuto è giusto se, ricucito, copre la stessa area con i fili nella
stessa direzione. Contare i punti uguali premierebbe chi copia.

## 6.1 Il banco

Il motore traduce il DST, NOVAstitch Designer ricuce l'`.nsd`, il banco confronta i due
DST. Il programma è fissato per versione e SHA-256.

| Prova | Che cosa guarda | Soglia |
|---|---|---|
| B.6 | Area in comune, oggetto per oggetto | {{config.check.areaMatch}} dell'area |
| B.7 | Errore medio di direzione, oggetto per oggetto | {{config.check.directionError}}° |
| B.8 | Il disegno intero: area, direzione, tagli, filo in più e in meno | nessuna, si riporta |

Un oggetto che passa B.6 e B.7 è «buono». Deve esserlo almeno il 90% di ogni tipo. Oggi:

| Tipo | Oggetti | Area % | Direzione % | Buoni % |
|---|---|---|---|---|
| Satin | {{raccolta.b6_satin_oggetti}} | {{raccolta.b6_satin_area}} | {{raccolta.b6_satin_direzione}} | {{raccolta.b6_satin_buoni}} |
| Riempimento | {{raccolta.b6_fill_oggetti}} | {{raccolta.b6_fill_area}} | {{raccolta.b6_fill_direzione}} | {{raccolta.b6_fill_buoni}} |
| Punto steso | {{raccolta.b6_running_oggetti}} | {{raccolta.b6_running_area}} | {{raccolta.b6_running_direzione}} | {{raccolta.b6_running_buoni}} |
| Appliqué | {{raccolta.b6_applique_oggetti}} | {{raccolta.b6_applique_area}} | {{raccolta.b6_applique_direzione}} | {{raccolta.b6_applique_buoni}} |

Le colonne danno la quota di oggetti che passano la prova. Dell'appliqué conta solo
l'area: il formato non ha un campo per la direzione della sua copertura.

B.8 è nata dopo. B.6 e B.7 guardano un oggetto alla volta: non vedevano una fascia
cucita sotto invece che sopra, né un filo che attraversa il disegno. Lo vedevano le
immagini.

## 6.2 I file di verità

Il gruppo 5 della raccolta sono disegni fatti apposta, con accanto un `verita.json`: tipo,
sottopunto, fermature, angolo. In `engine/tests/verita` ci sono invece `.nsd` scritti a
mano e cuciti da NOVAstitch Designer: il motore deve ritrovare quello che c'era.

## 6.3 Le tavole

I numeri dicono che un oggetto copre l'area giusta, non che un digitalizzatore lo avrebbe
disegnato così. Per questo ogni tappa è passata da tavole con l'originale accanto agli
oggetti, corrette una per una da un digitalizzatore. Ogni correzione è diventata una
regola con la sua causa, misurata su tutta la raccolta prima di essere tenuta.

## 6.4 Stesso ingresso, stessi byte

Lo stesso file con la stessa configurazione dà lo stesso `.nsd`, byte per byte, sia dal
programma nativo sia dal modulo WebAssembly. Una prova lo controlla a ogni modifica.
Niente date, niente numeri casuali, niente ordini che dipendono dalla macchina.
