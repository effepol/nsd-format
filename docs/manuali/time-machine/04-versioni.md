# 4. LE VERSIONI

Tutte le versioni sulla stessa raccolta: {{raccolta.file}} DST, {{raccolta.punti}} punti,
cartella `engine/tests/dst` al commit {{commit.raccolta}}. Ognuna è ricompilata dal suo
commit e ricucita con lo stesso programma, NOVAstitch Designer {{commit.cli}}.

| Tappa | Commit | manual % | Oggetti | Nodi | Tagli | Area % | Direz. ° |
|---|---|---|---|---|---|---|---|
| DST | - | - | - | - | {{raccolta.tagli_prima}} | - | - |
| M2 | {{commit.M2}} | {{raccolta.M2_manual}} | {{raccolta.M2_oggetti}} | {{raccolta.M2_nodi}} | {{raccolta.M2_tagli}} | {{raccolta.M2_area}} | {{raccolta.M2_direzione}} |
| M3 | {{commit.M3}} | {{raccolta.M3_manual}} | {{raccolta.M3_oggetti}} | {{raccolta.M3_nodi}} | {{raccolta.M3_tagli}} | {{raccolta.M3_area}} | {{raccolta.M3_direzione}} |
| M3B | {{commit.M3B}} | {{raccolta.M3B_manual}} | {{raccolta.M3B_oggetti}} | {{raccolta.M3B_nodi}} | {{raccolta.M3B_tagli}} | {{raccolta.M3B_area}} | {{raccolta.M3B_direzione}} |
| M4 | {{commit.M4}} | {{raccolta.M4_manual}} | {{raccolta.M4_oggetti}} | {{raccolta.M4_nodi}} | {{raccolta.M4_tagli}} | {{raccolta.M4_area}} | {{raccolta.M4_direzione}} |

`manual` è la quota di punti non riconosciuti. Tagli, area e direzione confrontano il
disegno ricucito con l'originale (capitolo 6), sui {{raccolta.b8_file}} file che hanno
tratti da confrontare.

I nodi dicono quanto è modificabile un disegno; area e direzione quanto gli somiglia
ricucito. M2 è perfetto nelle ultime due colonne e inutile nelle prime: è il DST con un
altro nome.

## 4.1 M2: la catena (0.2.0)

Lettura, fili, telaio, tagli e salti tradotti. Nessun riconoscimento: ogni tratto è un
`manual`. Serviva a provare la catena da un capo all'altro. È rimasta come livello
`commands`: `dst2nsd --mode commands`.

## 4.2 M3: il pioniere

Satin, punto steso, fermature e sottopunti, riconosciuti dalla sequenza dei punti. I
riempimenti restavano `manual`. Non è mai uscita.

## 4.3 Perché si è cambiato metodo

M3 tagliava la sequenza dei punti dove cambiava qualcosa, e poi classificava ogni pezzo.
Non reggeva per due cause:

- un satin con punti interi e spezzati alternati finiva in pezzi, e ogni pezzo sembrava un'altra cosa;
- sottopunti, fermature e collegamenti confondevano la forma, mentre il programma che cuce li rifà comunque da sé.

Se il servizio si rifà, non va ricostruito: basta sapere che c'è. Quindi prima le
coperture, dall'area dipinta, e tutto il resto come loro parametro.

## 4.4 M3B: prima le coperture

La catena del capitolo 3. Le colonne di una lettera stanno in un gruppo, i contorni sono
puliti, gli angoli ricostruiti. I riempimenti escono come tatami semplice. M3 e M3B hanno
lo stesso numero di motore (0.3.0): le distingue il commit.

## 4.5 M4: riempimenti, appliqué, schiuma (0.4.0)

- Passo, lunghezza e sfalsamento del tatami, misurati dalle righe.
- Riempimenti ad anelli: `circular`, `contour`, `spiral`.
- Cerchi veri, satin radi, appliqué, satin su schiuma.
- Di fermature e sottopunti si scrive solo il tipo.

## 4.6 M6: PES e JEF

Uscita insieme a M4, nella 0.4.0. Gli stessi disegni convertiti in PES e JEF danno gli
stessi tipi in {{raccolta.formati_uguali}} file su {{raccolta.formati}}. Quelli diversi:
{{raccolta.formati_diversi}}.
