# 12. AL PASSO CON QUELLO CHE VERRÀ

I formati macchina portano le stesse cose da decenni: dove va l'ago, dove salta, dove cambia
il colore. Intorno, macchine, programmi e laboratori sono andati avanti. NSD è fatto per
cambiare insieme al mestiere, senza chiedere a nessuno di buttare i propri file.

## 12.1 Dove vuole arrivare

Oggi un `.nsd` descrive il disegno. L'obiettivo è un file aperto che segue il lavoro dal
disegno al capo finito, letto e arricchito da tutti quelli che ci lavorano:

| Chi | Che cosa può portare il file |
|---|---|
| L'operatore, una persona o un robot | Che cosa cucire, con quali fili, su quale tessuto e telaio, in che ordine; che cosa è stato fatto |
| La macchina | Velocità, tensione, piedino e ago per ogni tratto; un piano dei punti modificabile a bordo macchina |
| Il magazzino | I fili con i metri previsti, gli stabilizzatori, i capi: che cosa serve e che cosa mettere da parte |
| La telecamera | Dove sta il capo nel telaio, per metterci sopra il disegno; che cosa è venuto male |
| Il lavoro seguente | Quanto ha tirato davvero il tessuto, quanto si è ristretta una colonna: misure al posto delle stime |
| Chi ne deve rispondere | Quando è stato cucito, su quale macchina, con quale risultato |

Sono obiettivi, non funzioni. La versione 1.0 contiene disegni e preset. I nomi per il resto
sono tenuti da parte (capitolo 9), così nessuno li usa per altro prima che siano definiti.

## 12.2 Una telecamera e uno strato di correzioni

Un esempio di quello che potrebbe arrivare. Si cuce il primo pezzo e una telecamera lo guarda.
Il contorno è finito 0,4 mm a sinistra del suo riempimento, perché il tessuto si è mosso tra un
colore e l'altro. Oggi un operatore lo vede, stima un valore e sposta il disegno a mano.

Quella misura potrebbe stare nel file: per ogni colore, di quanto è caduto lontano da dove
doveva, in x e in y. Il pezzo seguente si cuce con la correzione, la telecamera guarda di
nuovo, e la misura si affina.

Le correzioni sarebbero uno strato a sé, accanto al disegno e non dentro. Le forme restano
quelle disegnate. Lo stesso disegno può portare una serie di correzioni per una polo in piqué
su una macchina e un'altra per un cappellino su una seconda, e togliendo lo strato si riha
l'originale.

Niente di tutto questo è ancora definito. I nomi `vision` e `measured` sono riservati per
questo.

## 12.3 Che cosa lo rende possibile

- La sorgente, non il risultato. Un file di punti è legato a una misura, un tessuto, una densità. Forme e parametri si ricuciono quando cambia il tessuto, il filo o la macchina.
- Strati facoltativi. Ogni cosa nuova si aggiunge accanto a quello che c'è. Un programma usa gli strati che gli servono e conserva gli altri.
- Ciò che è sconosciuto sopravvive. Un programma scritto oggi non rovina un file scritto fra dieci anni: quello che non conosce lo riscrive com'era.
- Prima si prova, poi si standardizza. Chiunque può aggiungere dati con un nome suo, senza permesso. Quello che si dimostra utile a molti entra nello standard.
- Le modifiche hanno un passaggio. Una modifica incompatibile vuole una larga maggioranza e arriva con una migrazione pubblicata. Un file non diventa illeggibile perché il formato è cresciuto.

## 12.4 Che cosa non cambierà

- La specifica resta pubblica e gli schemi liberi, per programmi aperti e chiusi.
- Il formato non è di nessun programma, nemmeno di quello da cui nasce.
- Un formato macchina come il DST resta un'uscita valida: chi ha una macchina che legge solo DST non perde niente a tenere il disegno in NSD.

## 12.5 Che cosa resta al punciatore

Un computer trova un percorso corto meglio di chiunque di noi. Il percorso più corto non è
ancora un buon ricamo: quello dipende dai parametri, e i parametri vengono dall'esperienza su
quel tessuto e su quella macchina.

In un file di punti questo sapere va perso. In un `.nsd` si legge: la densità scelta, il
sottopunto, la compensazione. Con i preset si può conservare, chiamare con un nome, firmare e
passare ad altri, alle condizioni che decide chi l'ha fatto.

## 12.6 Chi lo può portare avanti

Chiunque trovi qualcosa che il formato non sa dire: un costruttore con un dispositivo nuovo,
un programmatore con un motore migliore, un laboratorio che lavora in un modo che il file non
descrive. Si entra con un'estensione o con una proposta (capitolo 13).
