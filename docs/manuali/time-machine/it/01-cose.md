# 1. COS'È

Time Machine è un motore di riconoscimento. Legge un file macchina (DST, PES, JEF) e
scrive un `.nsd`: un disegno con forme, tipi di punto e parametri, che si apre e si
modifica.

## 1.1 Che cosa c'è in un file macchina e che cosa manca

Un DST è l'uscita di un programma, come il G-code per una fresa: penetrazioni, salti,
cambi colore. Le decisioni del digitalizzatore hanno prodotto quei punti, ma nel file
non sono scritte: dove finisce una colonna e ne comincia un'altra, qual è il sottopunto,
qual è la densità, quali punti servono solo ad andare da una parte all'altra.

Chi ha solo il DST può ricucirlo. Per cambiarne la misura, il tessuto o una lettera deve
ridigitalizzarlo.

## 1.2 Che cosa ricostruisce

| Dai punti | Nell'.nsd |
|---|---|
| Zigzag fitto | Una colonna di satin tra due binari, con le linee di direzione |
| Righe parallele | Un riempimento: contorno, angolo, passo delle righe, sfalsamento |
| Riga singola | Un punto steso, semplice o triplo, con la sua lunghezza |
| Punti sotto una copertura | Il tipo di sottopunto, come parametro dell'oggetto |
| Punti fitti a un capo | Lo stile di fermatura, come parametro dell'oggetto |
| Colonne della stessa lettera | Un gruppo «Dividi e dirigi» |
| Salti e cambi colore | Tagli, collegamenti, fili |

Ciò che non riconosce resta un oggetto `manual`: ogni nodo è una penetrazione.

## 1.3 A chi serve

- A chi ha un archivio di DST fatti con programmi diversi e vuole portarlo in un formato aperto.
- A chi scrive un programma da ricamo e vuole importare file macchina come disegni modificabili.
- A chi vuole scrivere un motore suo: il capitolo 7 dice da dove partire.

Il motore è in Rust, con licenza MIT. Esiste come riga di comando (`dst2nsd`), come
libreria e come modulo WebAssembly. NOVAstitch Designer è il programma di riferimento:
ricuce gli `.nsd` del banco di prova.
