# 5. LE IMMAGINI: PRIMA, NSD, DOPO

(1) DST prima: i punti del file originale.
(2) NSD: gli oggetti riconosciuti da Time Machine. Blu = satin, verde = riempimento,
nero = punto steso, ocra = punti non riconosciuti (`manual`).
(3) DST dopo: l'`.nsd` ricucito da NOVAstitch Designer.

## 5.1 Scudetto (file 605), motore {{605.motore}}

![](605.png "1:0.018,0.055 2:0.355,0.055 3:0.691,0.055")

Dai {{605.punti_prima}} punti del DST Time Machine ricava {{605.oggetti}} oggetti,
disegnati con {{605.nodi}} nodi: {{605.satin}} satin, {{605.fill}} riempimenti,
{{605.running}} a punto steso. Punti non riconosciuti: {{605.manual}}%.

![](605-lettere.png)

Da vicino, nello stesso ordine: la R, la A e la C sono colonne di satin. Le linee che le
attraversano sono le linee di direzione. Dove due colonne si incontrano il blu è più scuro. Le colonne
della stessa lettera stanno in un gruppo «Dividi e dirigi»: nel file sono
{{605.gruppi}}.

| Punti | {{605.punti_prima}} -> {{605.punti_dopo}} |
| Tagli | {{605.tagli_prima}} -> {{605.tagli_dopo}} |
| Area in comune | {{605.area}}% |
| Direzione | {{605.direzione}}° di errore medio |
| Filo in più | {{605.in_piu_mm}} mm |
| Filo in meno | {{605.in_meno_mm}} mm |

I tagli aumentano per scelta. Time Machine non scrive oggetti che servono solo a
spostare il filo: l'`.nsd` resta pulito, e togliere i tagli di troppo è compito del
programma che cuce.

## 5.2 Lo stesso scudetto, quattro versioni

![](605-versioni.png "1:0.014,0.065 2:0.264,0.065 3:0.514,0.065 4:0.764,0.065")

(1) M2: {{605-versioni.M2_oggetti}} oggetti, {{605-versioni.M2_nodi}} nodi, {{605-versioni.M2_manual}}% non riconosciuto. Ricucito è uguale al DST, ma non si può modificare: ogni nodo è un punto.
(2) M3: {{605-versioni.M3_oggetti}} oggetti, {{605-versioni.M3_nodi}} nodi, {{605-versioni.M3_manual}}% non riconosciuto. Vede i satin, non i riempimenti.
(3) M3B: {{605-versioni.M3B_oggetti}} oggetti, {{605-versioni.M3B_nodi}} nodi, {{605-versioni.M3B_manual}}%. Cambia il metodo: prima le coperture.
(4) M4: {{605-versioni.M4_oggetti}} oggetti, {{605-versioni.M4_nodi}} nodi, {{605-versioni.M4_manual}}%. In più, lo sfalsamento delle righe nei riempimenti.

## 5.3 Alfabeto con grazie (file 612), motore {{612.motore}}

![](612-lettere.png "1:0.016,0.13 2:0.352,0.13 3:0.689,0.13")

Ogni lettera è un gruppo «Dividi e dirigi»: le aste e le grazie sono colonne a sé, e i
tagli dicono dove si incontrano. {{612.gruppi}} gruppi, {{612.satin}} satin, {{612.nodi}} nodi.

| Punti | {{612.punti_prima}} -> {{612.punti_dopo}} |
| Tagli | {{612.tagli_prima}} -> {{612.tagli_dopo}} |
| Area in comune | {{612.area}}% |
| Direzione | {{612.direzione}}° di errore medio |

![](612-versioni.png "1:0.014,0.13 2:0.264,0.13 3:0.514,0.13 4:0.764,0.13")

(1) M2: {{612-versioni.M2_oggetti}} oggetti, {{612-versioni.M2_nodi}} nodi.
(2) M3: {{612-versioni.M3_oggetti}} oggetti, {{612-versioni.M3_nodi}} nodi. Tutto è riconosciuto, ma le forme si intrecciano: la percentuale di `manual` da sola non basta a giudicare.
(3) M3B: {{612-versioni.M3B_oggetti}} oggetti, {{612-versioni.M3B_nodi}} nodi, colonne e grazie pulite.
(4) M4: {{612-versioni.M4_oggetti}} oggetti, {{612-versioni.M4_nodi}} nodi. Stesse forme; ora ogni lettera dice anche che il suo sottopunto si cuce tutto per primo.

## 5.4 Quadrato tatami (file 501), motore {{501.motore}}

![](501-alto.png "1:0.018,0.09 2:0.355,0.09 3:0.691,0.09")

| Punti | {{501.punti_prima}} -> {{501.punti_dopo}} |
| Tagli | {{501.tagli_prima}} -> {{501.tagli_dopo}} |
| Area in comune | {{501.area}}% |
| Direzione | {{501.direzione}}° di errore medio |

![](501-versioni.png "1:0.014,0.065 2:0.264,0.065 3:0.514,0.065 4:0.764,0.065")

(1) M2: {{501-versioni.M2_nodi}} nodi.
(2) M3: {{501-versioni.M3_nodi}} nodi, {{501-versioni.M3_manual}}% non riconosciuto. Il tatami non c'era ancora.
(3) M3B: {{501-versioni.M3B_oggetti}} oggetto, {{501-versioni.M3B_nodi}} nodi, con angolo, passo e lunghezza.
(4) M4: {{501-versioni.M4_oggetti}} oggetto, {{501-versioni.M4_nodi}} nodi. In più, lo sfalsamento delle righe.
