# 1. COS'È

NSD (Needlework Source Design, estensione `.nsd`) è il formato aperto del disegno
sorgente: forme, tipo di punto e parametri di ogni oggetto, ordine di cucitura, fili,
telaio, tessuto. I punti non ci sono: li genera il programma dai parametri.

DST, PES e gli altri formati macchina sono l'uscita. L'NSD è ciò che si modifica.

## 1.1 Principi

- Aperto. La specifica è pubblica e gli schemi sono liberi, anche per chi fa programmi chiusi o macchine.
- Leggibile. JSON indentato, nomi chiari, millimetri. Si apre in un editor di testo e si capisce.
- Validabile. Uno schema JSON dice esattamente che cos'è un file valido.
- Estensibile. Chi trova un campo che non conosce lo conserva e lo riscrive com'era.
- Neutrale. Nasce da NOVAstitch Designer, che è il programma di riferimento, ma le decisioni le prende un gruppo aperto.

## 1.2 Questo manuale e la SPEC

La fonte è `SPEC.md`, con gli schemi in `schema/`. Il manuale spiega. Dove manuale e SPEC
non coincidono vale la SPEC, e il manuale va corretto. La specifica 1.0 è ancora in bozza.

I nomi dei campi sono in inglese, come nel file. DEVE e DOVREBBE hanno il senso della SPEC
(MUST e SHOULD, RFC 2119).
