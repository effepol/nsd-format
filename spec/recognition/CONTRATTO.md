# TIMEMACHINE — motore di riconoscimento DST → NSD — Contratto dell'Architetto TIMEMACHINE

Bozza 7 · 15/12/2026 (bozza 1 del 25/11; la 7 il metodo «prima le coperture», D7–D12, e la tappa M3B; la 2 aggiunge le risposte D1–D5; la 3 le correzioni della revisione del Manager TIMEMACHINE; la 4 le risposte dell'Architetto NOVASTITCH a RD1–RD6 e il crate `testkit`; la 5 le convenzioni trovate nei DST reali di M1; la 6 quelle di embroidery-ksy, gli stop del programma d'origine in `CO` e il verso degli angoli) · Architetto TIMEMACHINE, per il Signor Poletti (approvazione) e il Manager TIMEMACHINE (revisione).
Riferimento: standard NSD, SPEC 1.0 (bozza), `nova.schemaVersion = 1`. Repository: `effepol/nsd-format`.

Questo documento è il contratto per gli Operai TIMEMACHINE che scriveranno il motore. Le specifiche dei formati sono in inglese, in `spec/recognition/schema/`, e ogni formato ha un esempio valido in `spec/recognition/examples/`. I valori predefiniti di ogni soglia sono in `spec/recognition/config.default.json`: nel codice non c'è nessuna soglia scritta.

## 0. Decisioni, fonti, principio

### 0.1 Decisioni in vigore

| Data | Decisione |
|---|---|
| 25/11 | Repository unico `effepol/nsd-format`. Codice in Rust con licenza MIT, compilato in libreria, WebAssembly e riga di comando `dst2nsd`; Python più avanti |
| 25/11 | **Tradurre, non copiare.** Le perdite sono accettate: per ogni parte del DST si sceglie l'equivalente NSD più vicino e si dichiara cosa è stato approssimato. Il `manual` si usa solo come ultima risorsa |
| 25/11 | Telaio quadrato della serie 5, 10, 15… cm, con 1 cm di agio per lato e il disegno al centro |
| 25/11 | Rasafilo = da 3 salti consecutivi in su (soglia configurabile) |
| 25/11 | Ogni cambio colore diventa un filo nuovo; gli stop voluti li corregge l'utente |
| 25/11 | Fermature e sottopunti si riconoscono e si traducono nel valore NSD più vicino |
| 25/11 | Dati del motore nell'estensione `io.github.effepol.recognition` finché il gruppo non approva `recognition` |
| 25/11 | Banco di prova con il Designer come programma esterno |
| 25/11 | «Importa e riconosci» nel Designer non è autodigitizing: è ammesso in Studio e in Assistito |
| 25/11 (risposte del Signor Poletti all'Architetto TIMEMACHINE) | **1 → b:** un oggetto per colonna o forma, con un gruppo per tratto |
| | **2:** lo scopo è ridurre al minimo il `manual`; la soluzione è al §3.4 |
| | **3:** soglie di successo 0,3 mm / 90% / 90%, valide per cominciare. Si rivedono a M4 |
| | **4:** tempi massimi approvati (§3.10) |
| | **5 → c:** si può leggere tutto il codice del Designer per ricavare i parametri di arrivo; non si copia nulla |
| 04/12 | **D1 → a:** compensazione a 0 negli oggetti importati e parametri di compensazione in `nova.edited`, così i preset non la raddoppiano (serve il sì del Designer, RD5) |
| 04/12 | **D2:** il 5% di penetrazioni in `manual` è un'**indicazione**, non un limite: alcuni file reali possono averne di più |
| 04/12 | **D3 → a:** paillettes conservate nella provenienza dell'oggetto, con avviso, finché `devices` non è definito |
| 04/12 | **D4:** il Signor Poletti fornisce solo DST pubblicabili: la raccolta di prova sta nel repository pubblico; niente repository privato |
| 04/12 | **D5:** colori dalle righe `TC` dell'intestazione quando ci sono; tavolozza fissa solo quando mancano |
| 04/12 (risposta di NOVASTITCH a RD5) | Il disegno riconosciuto ha tessuto `cotton` e filo 40 (`options.threadWeight` e `threads[].weight`): densità 1,0 e nessun sottopunto forzato, così i punti rigenerati restano quelli del DST. Se l'utente cambia tessuto o filo, cambia di proposito tutto il disegno |
| 04/12 (risposta a RD1) | Lo schema neutro lo porta nel repository l'Operaio TIMEMACHINE M0; NOVASTITCH poi cambia i suoi `$id` e i test |
| 04/12 (risposta a RD3) | Il banco scarica il binario `novastitch` da una pre-release pubblica con tag proprio (`cli-v…`), senza token |
| 04/12 (risposta a RD6) | «Cambio colore → stop» si fa insieme a «Importa e riconosci» (RD7), dopo la release **0.5.0** di NOVAstitch Designer (la release pubblica è uscita come 0.5.0 e non come 0.3: decisione del Signor Poletti, 04/12) |
| 06/12 | **D6: prima riconoscere, poi misurare.** La traduzione perde per definizione. Conta di più riconoscere che cosa è ogni parte (tipo, sottopunto, fermature, parametri) e come si dice in NSD, che l'esattezza della forma o l'uguaglianza dei punti tra il DST d'origine e quello rigenerato dall'NSD. Le tolleranze geometriche servono a trovare errori di calcolo, non a giudicare la traduzione (§0.3, §4, §4.9) |
| 13/12 | **D7: prima le coperture.** Si riconoscono prima le coperture (satin, riempimento, punto steso visibile). Tutto il resto dello stesso filo è **servizio**: sottopunto, fermatura, collegamento. Del servizio si tiene solo il tipo, che diventa un parametro dell'oggetto; i suoi punti non diventano oggetti. NOVAstitch Designer rifà collegamenti, fermature e sottopunti da sé (§2.1–2.3). **Corretta il 16/12 (Architetto TIMEMACHINE):** un collegamento resta un tipo di connessione quando una retta (`join`) lo rifà; diventa un oggetto a punto dritto solo quando segue una strada nascosta che una retta non fa. **Dal 22/12** questi oggetti si scrivono solo con `params.travelObjects` acceso; di base è spento (sotto). |
| 13/12 | **D8: la forma dall'area coperta.** Ogni tratto si dipinge su una griglia di 0,1 mm (la risoluzione del DST) con la larghezza del filo. Sagoma, colonne e linee di direzione vengono dall'area e dalla direzione misurata, non dalla sequenza delle penetrazioni (§2.2, §2.4) |
| 13/12 | **D9: il tipo prima della varietà.** Satin, punto steso e riempimento devono essere riconosciuti come tali. Le varietà sono parametri: si scrivono quelli riconosciuti, altrimenti nessuno (varietà «normale»). Una varietà non riconosciuta non è un errore e non porta a `manual` (§2.5) |
| 13/12 | **D10: larghezza costante = linea.** Un bordo satin, una colonna aperta di larghezza costante, il punto steso e le sue varianti (triplo, festone, zigzag) si scrivono come una linea con tipo di punto e larghezza: satin da linea di mezzo (`stitch.width`) o punto steso (§2.4) |
| 13/12 | **D11: angoli, prima la forma disegnata poi il tipo.** Negli angoli e nelle punte troppo stretti per la lunghezza del punto il programma d'origine arrotonda o accorcia: il motore prolunga i tratti dritti vicini fino a incontrarsi e ricostruisce lo spigolo disegnato. Poi il tipo (`SatinParams.cornerStyle`, `Node.corner`; contratto del Designer rev 2180) (§2.4, §2.5) |
| 13/12 | **D12: identità e origine del file.** Nello standard: `id` del documento e `source` (`kind`, `format`, `name`, `sha256`, `tool`, `level`). Il motore lavora in due livelli: `commands` (come M2: comandi tradotti, ogni tratto un `manual`, cuce come il DST) e `recognized` (il motore completo, valore di base) (§1.3, §3.8) |
| 13/12 | **Il motore serve alla migrazione:** chi ha un archivio di DST lo porta nel formato. La perdita è accettata (D6); i punti originali non vanno nel `.nsd` (`plan` resta riservato) |
| 15/12 (Signor Poletti) | Soglie del §2.9 approvate per cominciare, da tarare sulle tavole. Una colonna continua finché continua il suo zigzag (§2.3, punto 7). L'inclinazione uguale lungo tutta la colonna è voluta e resta (`shape.leanAngle`, `shape.leanSpread`). La fronda stretta di 601 resta satin. I gruppi «Dividi e dirigi» per le lettere passano da M4 a M3B (§5) |
| 16/12 (Architetto TIMEMACHINE) | **D7 corretta:** un collegamento è un `join` quando una retta lo rifà; diventa un oggetto a punto dritto (`recognized: "link"`) solo su una strada nascosta che una retta non fa. **Passaggi in vista:** `params.linkInSight` acceso, solo dove l'originale lasciava il filo in vista e sulla stessa strada entro `params.linkSameRoad` (0,4 mm), con `link.shownAsOriginal` e i mm nel rapporto (§2.4, §2.7). Tatami semplice in M3B. B.6 e B.7 obbligatori per chiudere, con almeno il 90% di oggetti buoni per tipo (§4.9). Le tolleranze di calcolo possono restare nel codice, elencate al §2.9 |
| 16/12 (Architetto NOVASTITCH) | Fatti **[D]** su ordine e collegamenti del Designer (r-motore `d22f232`): da quale capo entra ed esce un satin, `start` che non si gira, `join` sempre retto (§2.5) |
| 16/12 (Signor Poletti) | Punto steso, un disegno: ciò che è attaccato è un percorso unico (§2.4). Gruppi delle lettere dalle tavole di 508 e 612, entrata minima ai tagli `groups.overlap` 0,3 mm (§2.5, §2.9). Limite della catena intera: **6 s** nel job del CI, prima 3 s; in locale il tempo si stampa soltanto (§3.10, G) |
| 17/12 (Architetto TIMEMACHINE) | **Uscita a metà colonna** quando il pezzo seguente della lettera comincia sopra la colonna in corso; cuce così il CLI da cli-v0.7.0 (§2.5) |
| 22/12 (Architetto TIMEMACHINE) | `Node.corner` sul nodo della sagoma più vicino al vertice **interno** (NOVASTITCH rev 2205, §2.5). B.6 e B.7 su cli-v0.7.0-ottimizza.2 (§4.9). Gli **avanzi** di una o due penetrazioni tagliate da entrambi i lati non sono oggetti; i tre punti lunghi spezzati da salti (018 [1277] e [1279], 604 [3476]) restano `manual` (§2.7). **Traverse:** da 2 a 4 punti avanti e indietro sulla stessa retta sono punto steso visibile se ne resta scoperto almeno 1 mm continuo, fuori dalla colonna cucita subito dopo (§2.3). Eccezione all'uscita a metà colonna quando l'originale esce sul capo (002 o3, §2.5). Rischio aperto: satin di B.6/B.7 al minimo (§6) |
| 22/12 (Signor Poletti) | **`params.travelObjects` spento di base:** «l'nsd il più pulito possibile; più tagli fa niente, i tagli li toglie il Designer». Un collegamento è un `join` (punto dritto solo e nascosto, o dalla fine di un satin sulla strada dell'originale) oppure un taglio; nessun oggetto di passaggio (§2.5, §2.9, §3.4). **RACING C–I di 605 resta un taglio.** I tre satin incerti (010 o21, 012 o27, 017 o4) sono curve: proposta per M4 |
| 23/12 (Signor Poletti) | **La fermatura è una proprietà dell'oggetto, come il sottopunto.** Il motore dice **quale** fermatura c'è (`ties`, `machine.lockStart`/`lockEnd`, `lock.start`/`lock.end`: lo stile), non come si applica: grandezza, orientamento e posto li decide il Designer. Non si scrivono più `startScale`, `endScale`, `startLength`, `endLength`, `lockScale`, `lockLength`; la grandezza dell'originale è una perdita dichiarata una volta per tutto il file, `service.sizeNotKept` (§2.3, §2.5–2.7). Le ultime passate di un satin non sono una fermatura anche se l'ultimo punto è una mezza passata (605, dal record 8079) |
| 23/12 (Signor Poletti) | **Il sottopunto, come la fermatura:** è parte della sagoma a cui appartiene. Il motore dice se c'è e di che tipo; rifarlo con le sue regole è compito del Designer. Satin: solo gli interruttori `centerWalk`, `contourUnderlay`, `zigzagUnderlay`; riempimento: `underlay`, `underlayEdge`, `underlayCross`. Nessuna misura (passate, posizione, rientro, passo, lunghezza, angolo): `service.sizeNotKept`, dichiarata una volta per tutto il file (§2.6, §2.7). Nei gruppi il sottopunto della lettera si guarda tutto insieme: un frammento di uno o due punti non decide niente (`groups.underFirst`, §2.4) |
| 23/12 (Signor Poletti) | **Il satin rado.** Uno zigzag più rado di una copertura è sottopunto solo se poi ci si cuce sopra; se resta in vista è lui la copertura, un satin senza sottopunto (lettere di 018, anello di 020 e 022). Un satin può anche avere passate spezzate in punti senza un disegno regolare: conta che siano larghe uguali (§2.2, §2.3) |
| 23/12 (Signor Poletti) | **Revisione delle soglie di M4.** Cinque portate al centro del tratto in cui la raccolta non cambia: `cover.unevenRatio` 3,5, `cover.latticeShare` 0,5, `cover.latticeWidth` 1,4, `coverage.sparseDensity` 2,0, `coverage.sparseUnder` 0,4. Le altre restano. Cinque casi vicini ai confini visti e giusti (601 due foglie, 012, 015, 010); per le foglie di 601 e per 015 vanno bene sia satin sia tatami (§2.9) |
| 24/12 (Signor Poletti, testo concordato con NOVASTITCH) | **Che cosa scrive il motore (obiettivo).** «Il motore scrive ciò che legge esatto dal DST: partenza e arrivo di ogni oggetto (`start`, `end`), unione dritta tra due oggetti dove l'originale la fa (`link` `"join"`), tagli. Non scrive ciò che stima: grandezze, passi, angoli, numero di passate di fermature e sottopunti. Per quelli valgono i valori normali del Designer (tessuto e preset). All'apertura il Designer non sposta niente: capi, unioni e ordine li ricalcola solo Ottimizza, se l'utente la lancia, e solo per gli oggetti che Ottimizza può spostare.» **Misura in corso** (`params.route`, `params.ends`, §2.5): la 0.4.0 sceglieva i capi con meno tagli; ne uscivano girati circa 130 satin aperti su 598, 46 `join` oltre 3 mm fuori dalla strada dell'originale, 647 tagli ricuciti contro 435. **Signor Poletti, 24/12, con i numeri:** di base `"original"` e `"slant"`, cioè la rotta dell'originale con la pendenza giusta delle righe. Rimisurato lo stesso giorno con cli-v0.7.1-prova-strumenti.4.1: 756 tagli, satin 90,9%, direzione del disegno intero 3,2°, la più bassa dei sei casi |
| 24/12 (Signor Poletti) | **Arrivo dei satin.** `end` sta sull'ultima riga quando l'ultimo buco dell'originale è già del filo che va all'oggetto dopo; il `join` resta deciso da quel buco (§2.5) |
| 24/12 (Signor Poletti) | **Principio.** «Vogliamo un bel .nsd; il DST che ne deriva deve essere bello perché viene da un bel .nsd, non per altro.» Conseguenze (Architetto TIMEMACHINE): B.6, B.7, B.8 e i tagli servono a trovare gli errori di riconoscimento; restano soglie (90%), non obiettivi: mai una scelta nel motore fatta solo per un numero del banco. Se un numero scende con un `.nsd` più vero, si scrive la causa; se è il Designer, si segnala a NOVASTITCH e si accetta. Accanto al banco si riportano a ogni passo le misure del `.nsd` (§4.9) |
| 25/12 (Signor Poletti) | **`start` sul buco vero.** `params.ends` di base passa da `"slant"` a `"needle"`; `"slant"` resta in configurazione. Il calo del satin sul banco (91,7% → 86,8%) è accettato: è un limite del Designer, che cuce sempre la prima passata in squadra, non un errore del `.nsd`. Quale passata avanza si scrive in `firstPass` (§2.7), per il parametro che si farà con NOVASTITCH dopo la 1.0. **Inizio dei satin** sulla prima riga quando il primo buco è del filo che arriva, come per `end` (§2.5). **Passaggi nascosti:** dove l'originale passava nascosto e non c'è un `join`, il motore non scrive né taglio né `join`: decide il Designer (§2.5) |
| 25/12 (Signor Poletti) | **Forma, passo 6 di M5: approvato** («1 ok», «4 ok», «Sì il resto», sulle tavole). Righe ai capi, satin radi di 018, tratti a penna di 603 (§2.2–2.5). **Correzione alla riga qui sopra:** del calo 91,6% → 86,8% una parte era nostra e non del Designer. `start` stava un buco avanti rispetto alla prima riga e alcune forme perdevano le righe ai capi. Corretti, i satin buoni sono 89,5% (area 94,7%, direzione 94,1%, pesati per area 96,8%); al Designer resta la prima passata in squadra |
| 25/12 (Architetto TIMEMACHINE) | **Schiuma solo dopo una sosta** o un cambio colore prima del gruppo: condizione necessaria, non sufficiente. Se il gruppo è la prima cosa cucita la condizione si salta (§2.6). **Fiducia dal filo:** il filo che i parametri stenderebbero contro quello dei record (§2.5). **Records:** ogni penetrazione in un oggetto solo (§2.7) |
| 25/12 (Signor Poletti, Architetto TIMEMACHINE) | **606, la bandiera, nella raccolta pubblica** con il disegno da cui nasce (`verita.nsd`): il primo disegno intero misurato forma per forma (§4.9, appendice A). Con lei: tatami piccoli per i capi delle righe, punte delle colonne, vertici, lunghezze a caso nelle righe strette (§2.2–2.6). **Stessi punti, stesso `.nsd`:** 601 letto da DST, PES e JEF dà una forma sola (`frond_and_leaf_601`) |

### 0.2 Fonti

- **Formato DST:**
  - EduTech Wiki, «Embroidery format DST»;
  - KDE Liberty, «Tajima Ternary»;
  - pyembroidery (EmbroidePy, **licenza MIT** verificata sul file `LICENSE`, commit `c16d1b4` del 27/03/2024), `DstReader.py` ed `EmbPattern.interpolate_trims`.
  - embroidery-ksy (BroideryFab, **licenza MIT** verificata sul file `LICENSE`, commit `6e7c33e` del 26/11/2026), `formats/tajima_dst/README.md` e i campioni di `formats/tajima_dst/samples/`. Specifiche Kaitai Struct scritte da fatti, senza codice copyleft: si leggono come documentazione, non si usano per generare codice. È la prima fonte da citare per gli altri formati (M6).
- **Formati PES e JEF (M6):** embroidery-ksy, stesso commit, `formats/brother_pes/README.md`, `formats/brother_pec/README.md`, `formats/janome_jef/README.md` e i loro campioni; EduTech Wiki, «Embroidery format PEC» e «Embroidery format JEF»; pyembroidery 1.5.1 (MIT), `PecReader.py`, `PecWriter.py`, `JefReader.py`, `JefWriter.py`, e per le tavolozze `EmbThreadPec.py` ed `EmbThreadJef.py`.

  Il lettore si scrive da zero partendo da queste descrizioni. Consultare pyembroidery è permesso dalla regola sulle licenze, perché è MIT. Il lettore DST del Designer (`crates/formats/src/dst.rs`) è un port GPL di pystitch, che a sua volta deriva da pyembroidery: non si apre e non si copia.
- **Parametri di arrivo e convenzioni di esportazione:** codice di NOVAstitch Designer, **commit `b8c786a` (`main` del 04/12)**: è il solo riferimento del contratto. Letto la prima volta al commit `feb4e14` (25/11) e ricontrollato su `b8c786a`: da allora sono cambiati solo `model.rs` (parametri nuovi delle varietà, aggiunti al §2.6), `satin.rs`, `assemble.rs` e il nome della riga di comando (`novastitch`, RD3); le regole usate dal contratto sono rimaste uguali. È stato letto per ricavare **nomi, unità e valori predefiniti**, senza copiare codice. File letti:
  - `crates/core/src/model.rs`, `locks.rs`, `stitches/underlay.rs`, `stitches/satin.rs` (solo commenti e firme), `io.rs`, `plan.rs`;
  - `crates/formats/src/dst.rs` (solo il commento iniziale e l'intestazione scritta, per R3);
  - `crates/cli/src/main.rs`;
  - `schema/` (CC0).

  Ogni valore preso da qui è segnato **[D]** e va confermato dal Designer (richiesta RD2, §7.2).
- **Licenze delle dipendenze**, verificate su crates.io il 25/11. Sono tutte compatibili con MIT e nessuna è GPL:

  | Crate | Versione | Licenza | Uso |
  |---|---|---|---|
  | `serde`, `serde_json` | 1.0.229 / 1.0.154 | MIT o Apache-2.0 | lettura e scrittura JSON |
  | `sha2` | 0.11.1 | MIT o Apache-2.0 | impronta del file |
  | `libm` | 0.2.16 | MIT | trigonometria identica tra nativo e WebAssembly |
  | `i_overlay` | 9.2.0 | MIT o Apache-2.0 | unione di poligoni (forma dei riempimenti) |
  | `kurbo` | 0.13.1 | Apache-2.0 o MIT | curve di Bézier (M5) |
  | `wasm-bindgen` (con la funzione `serde-serialize`) | 0.2.130 | MIT o Apache-2.0 | WebAssembly |
  | `clap` | 4.6.10 | MIT o Apache-2.0 | riga di comando |
  | `jsonschema` (test e funzione `validate` della CLI, mai nel WebAssembly) | 0.63.1 | MIT; porta `borrow-or-share` con licenza **MIT-0** (approvata OSI, permissiva), ammessa in `deny.toml` solo per quel crate (04/12) | validazione degli schemi |
  | `wasm-bindgen-test` (solo test) | 0.3.80 | MIT o Apache-2.0 | test A.1 in Node |
  | `proptest` (solo test) | 1.12.0 | MIT o Apache-2.0 | file danneggiati generati a caso |

  Il CI fa girare `cargo deny check licenses`, che accetta solo MIT, Apache-2.0, BSD-2/3, ISC, Zlib e Unicode-3.0. Ogni dipendenza nuova passa da una PR che aggiorna questa tabella.

### 0.3 Cosa vuol dire «tradurre» nel motore

Ogni parte del DST cade in uno di quattro casi:

1. **Coperture:** punto steso, satin, riempimento. Diventano oggetti NSD con forma e parametri.
2. **Servizio** (D7): fermature, sottopunti, collegamenti. Non diventano oggetti: se ne riconosce il **tipo**, che diventa un **parametro** dell'oggetto a cui appartiene (`ties`/`lock`, interruttori del sottopunto, `link`, `underpath`). Dove passano i loro punti non conta: NOVAstitch Designer li rifà.
3. **Comandi:** salti, rasafili, cambi colore. Diventano `link`, `trimAfter` e fili.
4. **Residui:** le parti che nessuna traduzione riproduce entro la tolleranza. Diventano `manual`, ma solo il tratto minimo (§3.4).

Ogni traduzione dichiara le sue approssimazioni nel rapporto delle perdite (§2.7). Il successo si misura sull'equivalenza (§4.9), non sull'identità dei punti.

**Che cosa conta di più (D6, 06/12).** In ordine:

1. il **tipo** giusto di ogni parte: copertura, sottopunto, fermatura, collegamento;
2. i **parametri** che dicono come è fatta: angolo e distanza delle righe, densità del satin, tipo di sottopunto, stile di fermatura;
3. una **forma** che un digitalizzatore riconosce e modifica volentieri: pochi nodi, spigoli netti, poche linee di direzione;
4. solo per ultima, la **vicinanza dei punti** rigenerati a quelli d'origine.

Nelle scelte in dubbio vince il punto più alto della lista. Un oggetto con tipo e parametri giusti e forma un po' diversa è meglio di uno che rifà i punti esatti senza dire che cosa sono. Per questo il gradino 3 della scala (§3.4) preferisce un tipo con confidenza bassa a un `manual`, e la forma del satin (§2.4) toglie pioli anche a costo di allontanarsi dalle penetrazioni.

## 1. Mappa

### 1.1 Il file DST

**Intestazione.** Sono i primi 512 byte del file. Contengono righe di testo ASCII `XX:valore`, separate da CR (0x0D, alcuni programmi usano LF). La sezione di testo finisce con 0x1A e il resto è riempito di spazi.

| Campo | Larghezza | Significato | Uso nel motore |
|---|---|---|---|
| `LA` | 16 | Etichetta del disegno | NSD `name` (se vuota: nome del file senza estensione) |
| `ST` | 7 | Numero di record | Controllo di coerenza (avviso `header.stCount`) |
| `CO` | 3 | Cambi colore e stop | Controllo di coerenza (avviso `header.coCount`) |
| `+X` `-X` `+Y` `-Y` | 5 | Ingombro in 0,1 mm dal punto d'inizio, valori assoluti, y verso l'alto | Controllo di coerenza (avviso `header.extents`) |
| `AX` `AY` | segno + 5 | Posizione finale rispetto al punto d'inizio | Controllo di coerenza (avviso `header.last`) |
| `MX` `MY` | segno + 5 | Spostamento per disegni a più parti; di solito 0 | Conservato in `header.fields` |
| `PD` | 6 | Disegno precedente, di solito `******` | Conservato |
| `AU`, `CP`, `TC` | — | Autore, copyright, fili (`TC:#rrggbb,descrizione,codice`). Li scrivono alcuni programmi, non tutti (fonte pyembroidery) | `TC` → colori dei fili (§1.3); gli altri si conservano |

**Corpo.** Record di 3 byte (b0, b1, b2). Lo spostamento è in **ternario bilanciato**, in unità di 0,1 mm, con y verso l'alto, al massimo ±121 per asse:

| Peso | dx: +/− | dy: +/− |
|---|---|---|
| ±1 | b0 bit 0 / bit 1 | b0 bit 7 / bit 6 |
| ±3 | b1 bit 0 / bit 1 | b1 bit 7 / bit 6 |
| ±9 | b0 bit 2 / bit 3 | b0 bit 5 / bit 4 |
| ±27 | b1 bit 2 / bit 3 | b1 bit 5 / bit 4 |
| ±81 | b2 bit 2 / bit 3 | b2 bit 5 / bit 4 |

I bit 0 e 1 di b2 valgono sempre 1. Il comando si ricava da b2, **controllando le condizioni in quest'ordine**:

1. `b2 & 0xF3 = 0xF3` → fine;
2. `b2 & 0xC3 = 0xC3` → cambio colore o stop (un solo codice);
3. `b2 & 0x43 = 0x43` → modalità paillettes, accesa o spenta;
4. `b2 & 0x83 = 0x83` → salto (con la modalità paillettes accesa: lancio di una paillette);
5. altrimenti → punto.

Anche un cambio colore o un salto possono portare uno spostamento, e il lettore lo applica.

**Convenzioni**, cioè regole non scritte nel formato:

- **Rasafilo:** il DST non ha un codice di taglio. Molti programmi lo scrivono come più salti consecutivi; pyembroidery ne usa 3, (+2,+2), (−4,−4), (+2,+2), e il Designer fa lo stesso **[D]**.
- **Salti lunghi:** un salto oltre 12,1 mm è spezzato in più salti.
- **Punto d'ancoraggio:** dopo un salto alcuni programmi scrivono un punto di lunghezza 0 (il Designer sì **[D]**).
- **Codice di fine:** di solito è preceduto da un cambio colore, e alcuni file non lo hanno.
- **Convenzioni trovate nei DST reali** (raccolta di M1, `engine/tests/dst/`):
  - un byte `0x1A` (fine file DOS) dopo il codice di fine: un programma professionale generico (019) e i file 001–008, la monotesta Topwisdom (020, 021);
  - `ST` = record **meno uno** (la fine non è contata): un programma professionale generico (019) e 001–008; `ST` = tutti i record, fine compresa: Topwisdom (020–022) e l'esempio del contratto;
  - `CO` = numero dei **colori**, cioè cambi colore + 1: Topwisdom (020–022);
  - salti iniziali fino al primo punto (spesso 3 o più) e salti finali che tornano al punto d'inizio;
  - `AX` scritto con «cifre negative» dal firmware Topwisdom (022: `- /..-` per −1223);
  - dai campioni di embroidery-ksy (Wilcom, Premier+ di VSM, Wings My Editor): dopo la fine `1A` (Wilcom, Premier+) oppure `1A 00 00` (My Editor); `CO` = cambi colore (Wilcom) oppure colori (Premier+, My Editor); `ST` = tutti i record (Wilcom, My Editor), mentre Premier+ scrive 245 per 248 record, per un motivo che non si conosce; `LA` troncata a 8 caratteri (Wilcom); `AX`/`AY` lasciati a zero (Premier+, My Editor); numeri scritti come `+    0`, `     0` (senza segno) o `    +0` (segno dopo gli spazi); My Editor scrive un `00` dopo il `1A` dell'intestazione;
  - intestazioni sbagliate di NOVAstitch File Editor (009–018): `LA:Untitled`, `ST` senza una regola, `+Y`/`−Y` scambiati (`AX`/`AY` invece giusti).

**Varianti da trattare** (avvisi al §1.5):

- intestazione assente o illeggibile;
- record troncato in fondo al file;
- dati dopo la fine, oppure fine assente;
- cambio colore come primo record (blocco vuoto);
- paillettes;
- intestazione in una codifica diversa da UTF-8 (i byte si leggono come Latin-1).

### 1.2 Precisione

Il lettore lavora in **interi** (unità di 0,1 mm) e accumula le posizioni in `i64`. La conversione in mm avviene una sola volta, `mm = unità / 10`, nel momento in cui scrive `stitches.json`. Così ogni coordinata ha al massimo un decimale e la somma di 100.000 spostamenti non accumula errore. I passi successivi calcolano in `f64` e scrivono al massimo 6 decimali (SPEC §3).

### 1.3 Dal DST all'NSD, campo per campo

| NSD | Da dove viene | Regola |
|---|---|---|
| `version` | — | `1` |
| `name` | `LA` | Testo tagliato; se vuoto o segnaposto (`write.placeholderLabels`, predefinito `["Untitled"]`), nome del file senza estensione |
| `threads[]` | Blocchi di colore | Uno per blocco, `id` `t1…tn`, `name` «Colore n», `weight: 40`. Colore: dal `TC` n-esimo se c'è e `write.useHeaderColors` è attivo, altrimenti dalla tavolozza fissa `write.palette` (16 colori, poi si ricomincia). `brand` e `code` assenti |
| `hoop` | Ingombro | `{name: "Telaio N × N cm", width: N·10, height: N·10, shape: "rect"}` (§3.7) |
| `fabric` | — | `"cotton"`: il DST non dice il tessuto, e il cotone ha densità 1,0 e nessun sottopunto forzato, quindi non cambia i punti (decisione del 04/12) |
| `options.threadWeight` | — | `40`: densità del filo 1,0 (decisione del 04/12) |
| `machine` | Fermature trovate | `ties: true`; `lockStart`/`lockEnd` = stile più frequente all'inizio e alla fine; nessuna grandezza né lunghezza (23/12, §2.6) |
| `machine.maxStitch` | Punti più lunghi | Solo se il DST ha punti più lunghi di `params.maxStitch.above` (12,1 mm): il punto più lungo, arrotondato per eccesso a `params.maxStitch.step` (0,1 mm), al massimo `params.maxStitch.cap` (17,2 mm). Senza punti così lunghi non si scrive (esito di W.3 in M2; M3, test M3.6) |
| `options.origin` | Punto d'inizio del DST | La sua posizione nel telaio, cioè la traslazione. Il Designer la usa come 0,0 quando esporta **[D]** (`DesignOptions.origin`): un DST importato e riesportato tiene lo stesso punto d'inizio sulla macchina, e il banco di prova confronta i punti senza ricentrare |
| `objects[]` | Oggetti riconosciuti | In ordine di cucitura (§2.5) |
| `objects[].group`, `groupNames` | Tratti | Se un tratto dà più di un oggetto: `group` = id del tratto, `groupNames[id]` = «Colore 2 · tratto 3» (decisione 1 → b). Un tratto con un solo oggetto non ha gruppo |
| `objects[].trimAfter` | Rasafilo dopo il tratto | `true` sull'ultimo oggetto del tratto. Un rasafilo **prima del primo punto** del file (salti iniziali) non diventa nulla: non c'è un oggetto prima |
| `objects[].link` | Collegamento al successivo | 1–2 salti senza taglio → `"jump"`; continuità cucita (stesso tratto) → `"join"`; prima di un cambio colore → assente |
| `objects[].ties`, `lock`, `forceLock` | Fermature | §2.6 |
| `nova.app` | — | `{name: "dst2nsd", version}` |
| `id`, `source` (D12, quando lo standard li ha) | — | `id`: UUID nuovo; `source`: `{kind: "converted", format: "dst", name, sha256, tool: {name: "dst2nsd", version}, level: "commands" \| "recognized"}` |
| `nova.ext["io.github.effepol.recognition"]` | Provenienza | Schema `recognition.schema.json`, `$defs/document` |
| `objects[]["io.github.effepol.recognition"]` | Provenienza dell'oggetto | `$defs/object` |

Il motore non scrive mai chiavi semplici (senza punto) che non siano nello schema dello standard (test W.8).

### 1.4 Coordinate

`stitches.json` usa il sistema **start-y-down**: (0, 0) è il punto d'inizio, la y va verso il basso e la y del DST si inverte **una volta sola**, nel lettore. I passi 2–5 lavorano in questo sistema. Solo lo scrittore (passo 6) sposta tutto nel telaio:

`x_nsd = x + offset[0]`, `y_nsd = y + offset[1]`, con `offset = round_0,1(lato/2 − centro dell'ingombro)`.

L'arrotondamento a 0,1 mm (`write.snapOffset`) tiene ogni nodo `manual` sulla griglia del DST; il disegno si sposta dal centro esatto al massimo di 0,05 mm. La trasformazione completa sta in `transform` (unità 0,1, y invertita, offset), quindi il percorso inverso è esatto (test W.2).

### 1.5 Avvisi del lettore

| Codice | Quando | Cosa fa il lettore |
|---|---|---|
| `header.missing` | Mancano i primi 512 byte con `LA:` | Prova il corpo a 512 e a 0 e prende la lettura con meno record non validi (a parità, 0). L'inizio scelto va in `header.bodyStart` |
| `header.stCount` | `ST` diverso **sia** dal numero dei record (fine compresa) **sia** da quel numero meno uno | Vale ciò che dicono i record. `ST` = record o record − 1 sono normali, senza avviso |
| `header.coCount` | `CO` **maggiore** del numero di record `color` + 1 | Come sopra. Sono normali tutti i valori fino a `color` + 1: cambi colore + 1 (numero dei colori, Topwisdom, Premier+), cambi colore (Wilcom), e meno ancora quando il programma non conta gli stop, che nel file sono lo stesso `C3` (program of origin, file 701: `CO` = 0 con un `C3`) |
| `header.extents` | `+X −X +Y −Y` diversi sia dall'ingombro delle penetrazioni sia da quello di tutti i record | Come sopra |
| `header.extentsSwapped` | `+Y` e `−Y` corrispondono ai record solo scambiati (NOVAstitch File Editor, 009–018) | Al posto di `header.extents`, così il difetto del programma si riconosce |
| `header.last` | `AX`/`AY` diversi dall'ultima posizione, **tranne** `AX` = `AY` = 0: molti programmi e macchine li lasciano a zero (Premier+, My Editor, Topwisdom 020), e non è un avviso | Come sopra |
| `header.unreadable` | Un campo numerico (`ST`, `CO`, `±X`, `±Y`, `AX`, `AY`) non si legge come numero | Conserva il testo in `fields`, salta quel controllo e dice prefisso e testo. Le «cifre negative» del firmware Topwisdom **non** si decodificano: i record bastano |

I campi numerici si leggono così: spazi ignorati, segno facoltativo (assente = +) prima o dopo gli spazi, poi le cifre. `+    0`, `     0` e `    +0` valgono tutti 0.
| `header.encoding` | Righe non UTF-8 | Legge in Latin-1; un solo avviso con il numero di righe |
| `record.invalid` | Bit 0 e 1 di b2 non impostati | Decodifica comunque e segnala il primo indice e il conteggio |
| `record.truncated` | Ultimo record più corto di 3 byte | Scarta solo quei byte |
| `end.missing` | Nessun codice di fine | Il file finisce all'ultimo record |
| `end.trailing` | Dati dopo la fine, **esclusi** i due trailer noti `1A` e `1A 00 00`, che non danno avviso | Li ignora e segnala quanti byte |
| `color.empty` | Cambio colore senza punti prima | Non crea un blocco vuoto |
| `sequins.present` | Paillettes nel file | Le conserva in `records`. Nell'NSD non c'è un equivalente (nome riservato `devices`): vanno nella provenienza dell'oggetto, con l'approssimazione `sequins.notInNsd` (D3 → a, 04/12) |

Avvisi dei soli PES e JEF (M6):

| Codice | Formato | Quando | Cosa fa il lettore |
|---|---|---|---|
| `header.version` | PES | Versione che nessuna fonte del §1.6 nomina | Legge lo stesso il blocco PEC |
| `pec.offset` | PES | Il puntatore dell'intestazione non porta al blocco PEC | Cerca il blocco dai suoi byte fissi (`LA:` e, 517 byte dopo, `31 FF F0`) |
| `pec.startMissing` | PES | Manca il punto d'inizio prima dei record (§1.6) | Legge come record anche quei 4 byte |
| `header.hoop` | JEF | Sempre | Dice il telaio dell'intestazione, che non si usa |

Gli altri codici valgono anche qui, con questo significato:

- `header.missing`: manca la firma `#PES`/`#PEC`, oppure in un JEF l'inizio dei punti non torna con il numero dei colori (si parte da `0x74` + 8 × colori);
- `header.coCount`: più colori nell'intestazione che cambi colore + 1;
- `header.extents`: misura (PES) o distanze dal punto d'inizio (JEF) diverse da quelle dei punti e di tutti i record, oltre 0,1 mm;
- `header.stCount` (JEF): il numero di parole di 2 byte non torna;
- `header.encoding` (PES): nome non ASCII;
- `record.invalid`: bit `0x40` in un valore lungo del PEC; comando JEF diverso da `01`, `02`, `10` (letto come salto);
- `record.truncated`, `end.missing`, `end.trailing` (JEF), `color.empty`: come nel DST. Nel PEC dopo la fine ci sono le miniature: non danno avviso.

### 1.6 Il file PES

Fonti: embroidery-ksy `formats/brother_pes` e `formats/brother_pec`; EduTech Wiki, «Embroidery format PEC»; pyembroidery `PecReader.py` e `PecWriter.py` (§0.2).

Un PES ha due parti: il disegno del programma (oggetti del PE-Design) e il **blocco PEC**, cioè ciò che la macchina cuce. Si legge **solo il blocco PEC**. Un file `#PEC0001` è il blocco da solo: si legge allo stesso modo, con `source.format` = `pes`.

| Dove | Byte | Contenuto | Uso nel motore |
|---|---|---|---|
| File, 0 | 4 + 4 | `#PES` e versione (`0001`…`0100`), oppure `#PEC0001` | `header.fields.PES` o `.PEC`; avviso `header.version` |
| File, 8 | 4 | Posizione del blocco PEC (little-endian); in un `#PEC` il blocco comincia qui | Inizio della lettura; avviso `pec.offset` |
| Blocco, 0 | 3 + 16 | `LA:` e nome del disegno | `header.label` → NSD `name`; `fields.LA` |
| 48 | 1 + n | Numero dei colori meno uno (`FF` = nessuno) e un indice per blocco nella tavolozza Brother | `header.threads` |
| 514 | 3 | Posizione delle miniature, da 512 | Limite della lettura: le miniature non sono punti |
| 520, 522 | 2 + 2 | Larghezza e altezza, 0,1 mm | `fields.width`, `fields.height`; avviso `header.extents` |
| 528 | 2 + 2 | **Punto d'inizio**: distanza dai bordi sinistro e alto del disegno, scritta come `0x9000` + valore | `fields.start`. **Non è un record** |
| 532 | — | Record | `records`; `header.bodyStart` |

**Record.** Lo spostamento x e poi y, in 0,1 mm, con **y verso il basso**: non si inverte. Ogni valore ha una di due forme:

- 1 byte `0xxxxxxx`: 7 bit in complemento a due, −64…63;
- 2 byte `1ftjvvvv vvvvvvvv`: 12 bit in complemento a due, −2048…2047; `j` (`0x10`) = salto, `t` (`0x20`) = taglio, `f` (`0x40`) sconosciuto. Il bit vale se sta su uno dei due assi.

`FE B0 xx` = cambio colore o stop, senza spostamento (`xx` alterna 2 e 1: non dice nulla). `FF` = fine.

**Taglio.** È scritto: un gruppo di salti consecutivi con almeno un bit `0x20` è **un** taglio, di qualunque lunghezza. Senza quel bit non è un taglio, per quanti salti abbia. `read.trimJumps` non si usa.

**Punto d'inizio che manca.** I 4 byte a 528 hanno la stessa forma di un salto. Brother PE-Design, Wilcom, Premier+, My Editor, il campione `random1-ew` e NOVAstitch ci scrivono il punto d'inizio; pyembroidery 1.5.1 lo tralascia, e lì c'è già il primo record. Si riconosce dal valore: è il punto d'inizio se è uguale (± 0,1 mm) alla distanza dai bordi calcolata dai record che seguono, oppure al centro della misura dichiarata (Premier+ v10 e My Editor dichiarano il telaio). Altrimenti è un record, con l'avviso `pec.startMissing`. **Limite noto:** se il disegno di pyembroidery comincia esattamente nel suo angolo in alto a sinistra (016) le due letture coincidono, e il disegno resta uguale ma il punto d'inizio si sposta del primo salto.

### 1.7 Il file JEF

Fonti: embroidery-ksy `formats/janome_jef`; EduTech Wiki, «Embroidery format JEF»; pyembroidery `JefReader.py` e `JefWriter.py` (§0.2). Interi little-endian.

| Byte | Contenuto | Uso nel motore |
|---|---|---|
| 0x00 | Inizio dei punti: `0x74` + 8 × colori (+ 22 nel JEF+) | Firma del formato: un JEF non ne ha un'altra |
| 0x04, 0x08 | Valore fisso (di solito `0x14`); data, 14 cifre | `fields.flags`, `fields.date` |
| 0x18 | Numero dei colori | `fields.colors`; avviso `header.coCount` |
| 0x1C | Lunghezza dei punti in parole di 2 byte, fine compresa | `fields.points`; avviso `header.stCount` |
| 0x20 | Telaio: 0 = 110 × 110, 1 = 50 × 50, 2 = 140 × 200, 3 = 126 × 110, 4 = 200 × 200 mm (da pyembroidery, non controllati su una macchina) | `fields.hoop`; avviso `header.hoop` |
| 0x24 | Distanze dal punto d'inizio: sinistra, alto, destra, basso (JEF+: alto, sinistra, basso, destra) | `header.extents`; avviso `header.extents` |
| 0x34 | Distanze dai bordi di quattro telai | Non si leggono |
| 0x74 | Un indice per colore nella tavolozza Janome; poi altrettanti valori, sempre 13 | `header.threads`. 0 = stop senza filo: resta il colore di prima |

**Record.** `dx dy`, un byte con segno per asse, in 0,1 mm, **y verso l'alto**: si inverte una volta, come nel DST. Se il primo byte è `80` è un comando: `80 01 dx dy` cambio colore o stop, `80 02 dx dy` salto, `80 10` fine.

**Taglio** (decisione del 22/12). Un salto a zero, `80 02 00 00`, è un taglio dichiarato, e un gruppo di salti consecutivi è **un taglio solo**, per quanti salti a zero abbia: NOVAstitch ne scrive tre per taglio, seguiti dallo spostamento. Un gruppo senza salti a zero è un taglio da `read.trimJumps` salti in su, come nel DST. I due JEF del programma Janome in raccolta non hanno salti a zero, quindi vale la regola dei 3 salti (confermata dall'Architetto TIMEMACHINE, 22/12). La causa: un salto JEF arriva a 12,7 mm per asse, quindi uno spostamento oltre circa 25 mm (2 × 12,7 = 25,4 mm) è scritto con almeno 3 salti ed è un taglio, come nel DST (L.8). Sulla macchina il taglio dipende anche dalle sue impostazioni, che nel file non ci sono.

## 2. Formati intermedi e regole di traduzione

### 2.1 La catena

```
file.dst ─1─▶ stitches.json ─2─▶ regions.json ─3─▶ classified.json ─4─▶ shapes.json ─5─▶ objects.json ─6─▶ file.nsd
```

Dalla bozza 7 (D7, D8) il passo 2 non taglia più la sequenza in strati fini: taglia grosso e **dipinge**. Il passo 3 trova le coperture e assegna il servizio.

Ogni passo legge `stitches.json` più il file del passo precedente. Gli intermedi **puntano ai record per indice e non li copiano**: un passo si può sostituire senza toccare gli altri. Ogni file ripete `source` (con lo SHA-256) e un passo rifiuta ingressi con impronte diverse (errore `source.mismatch`). Ogni file porta `engine`, la parte di configurazione usata e i suoi avvisi.

| File | Schema | Esempio | Contenuto |
|---|---|---|---|
| `stitches.json` | `schema/stitches.schema.json` | `examples/stitches.json` (da `examples/esempio.dst`) | Tutti i record, in mm, con i comandi; blocchi; rasafili dedotti; intestazione |
| `regions.json` | `schema/regions.schema.json` (nuovo, M3B; sostituisce `segments`) | `examples/regions.json` | Blocchi → tratti → **regioni**: zone dipinte come poligoni con buchi, densità, campo di direzione campionato, ordine di cucitura, record coperti |
| `classified.json` | `schema/classified.schema.json` (rivisto in M3B) | `examples/classified.json` | Coperture con classe, confidenza e candidati; servizio con il suo tipo e la copertura a cui appartiene |
| `shapes.json` | `schema/shapes.schema.json` | `examples/shapes.json` | Forma ricostruita di ogni oggetto: sagoma, binari o linea di mezzo, tagli, linee di direzione, angoli |
| `objects.json` | `schema/objects.schema.json` | `examples/objects.json` | Oggetti NSD con parametri e provenienza, ancora nel sistema start-y-down |
| `.nsd` | schema dello standard + `schema/recognition.schema.json` | `examples/esempio.nsd` | Il risultato |

Tutti gli schemi sono JSON Schema 2020-12 e fanno riferimento a `common.schema.json`; gli `$id` sono `urn:nsd:recognition:*`. Gli schemi `regions` e `classified` li scrive o li rivede l'Operaio di M3B con la sua PR, secondo questo contratto, insieme agli esempi. Gli esempi descrivono un disegno minimo: un punto steso con fermature, un rasafilo, una colonna satin con sottopunto centrale. Sono validati contro gli schemi, ed `esempio.nsd` è validato anche contro lo schema dello standard.

### 2.2 Tagliare e dipingere (passo 2)

1. **Blocchi:** si taglia a ogni record `color`.
2. **Tratti:** dentro un blocco si taglia a ogni rasafilo e a ogni gruppo di 1–2 salti. `end` dice cosa segue il tratto. **Dentro un tratto non si taglia più** (niente punti di cambiamento sulla sequenza): è il taglio fine che spezzava i satin del programma d'origine con punti interi e spezzati alternati (602).
3. **Dipingere** (D8). Ogni tratto si dipinge sulla sua griglia, limitata al riquadro del tratto, con passo `coverage.cell` (0,1 mm, la risoluzione del DST: ogni penetrazione cade su una cella). Ogni punto è un segmento largo `coverage.threadWidth` (0,4 mm per il titolo 40, proporzionale agli altri titoli). Per ogni cella:
   - **copertura per direzione:** 12 piani di 15°; ogni punto si dipinge nei piani entro `coverage.directionTolerance` (30°) dalla sua direzione;
   - **ordine:** il punto cucito per ultimo.

   La griglia è a numeri interi e deterministica (nativo = WebAssembly, `libm`); si libera dopo il passo. In `regions.json` vanno i poligoni, non la griglia, e la direzione campionata ogni `coverage.fieldStep` (1 mm).
4. **Regioni** (rivisto in M3B, tavole del 15/12). La densità da sola non distingue una copertura da una riga: un filo dipinto largo 0,4 mm vale 1/0,4 = 2,5 mm/mm² sotto di sé, e un satin con distanza 0,4 mm circa 5 (due traversate per passo), non 2,5 come diceva la bozza 7. Conta il **filo parallelo affiancato**:
   1. **copertura** è, in ogni piano di direzione, ciò che è largo almeno `coverage.minWidth` (1,0 mm); un punto è di copertura se almeno `coverage.minShare` (60%) della sua lunghezza sta nella copertura della sua direzione;
   2. uno **zigzag rado** non è copertura: passo sullo stesso lato ≥ `coverage.sparseStep` (1,0 mm), oppure ≥ `coverage.sparseRatio` (2) volte il passo della copertura cucita sopra (509);
   3. pochi punti scartati in un **ventaglio** stretto tornano nella copertura (605, B piccole);
   4. i punti di copertura consecutivi o vicini si uniscono se la direzione cambia meno di `coverage.directionBreak` (35°); oltre, sono regioni diverse, salvo che il contatto sia cucito di seguito. Chi è cucito dopo sta sopra;
   5. una colonna cucita in **due metà**, con un tragitto dritto in mezzo, stessa direzione e stessi bordi, è una regione sola (612);
   6. ciò che è largo quanto un filo (un tragitto nella direzione dei punti) si taglia dalla regione; così pure, all'inizio e alla fine di un pezzo a zigzag, i punti che proseguono dritti invece di tornare indietro: sono il tragitto verso la colonna vicina, anche quando finisce nascosto sotto di essa (605, A e B piccole; 003);
   7. una colonna continua **finché continua il suo zigzag**, anche in una punta più stretta di `coverage.minWidth` (601), attraverso un punto più lungo dei vicini (010) o un buco di pochi punti (605). Da ogni capo di un pezzo, il punto seguente è della colonna se torna indietro sul precedente, avanza nello stesso verso, ha un passo da copertura (sotto `coverage.sparseRatio` volte quello del pezzo e sotto `coverage.sparseStep`) e una direzione entro `coverage.directionBreak` dai vicini. La direzione è quella di **due** punti, il nuovo e quello prima: uno solo pende di mezzo passo, e su una colonna larga 0,6 mm sono 20°; da solo può pendere al massimo di questo. Il verso si misura sui soli punti della colonna (25/12, prova `a_column_goes_on_in_a_narrow_tip`). Le **colonne piccole** (`coverage.short*`) si cercano dopo, in ciò che resta: prima, un decimo di millimetro decideva se la radice di una foglia di 601 era una colonna a sé. A un capo libero non può essere più lungo di 1,25 volte i precedenti: è il tragitto (508). Decisione del Signor Poletti, 15/12;
   8. una regione ha area ≥ `coverage.minArea`, densità ≥ `coverage.minDensity` misurata sui soli suoi punti, e almeno `coverage.minStitches` punti; se sta per almeno `coverage.hiddenShare` (90%) sotto una regione successiva dello stesso tratto è sottopunto, cioè servizio.
   9. **satin rado** (23/12, 018, 020, 022): una regione sotto `coverage.minDensity` vale lo stesso, con `sparse: true`, se è un satin senza sottopunto. Servono tutte queste cose:
      - densità ≥ `coverage.sparseDensity` e area ≥ `coverage.sparseArea` (sotto, è un angolo o un collegamento: 011, 603);
      - passate che tornano indietro: almeno `coverage.sparseZigzag` dei suoi punti. Una passata può essere spezzata in più punti dritti, entro `coverage.sparseStraight`; in questo caso i suoi pezzi vanno tutti con lei;
      - passate lunghe quasi come la seguente: scarto mediano sotto `coverage.sparseUneven` (018, 020: fino a 0,08; ciuffi di 010: da 0,17);
      - penetrazioni interne senza un disegno che si ripete: sotto `coverage.sparseRegular`, contando in fila due penetrazioni entro `coverage.sparseLattice`. Un riempimento rado non è ancora una copertura;
      - niente cucito dopo sopra di lei: se una regione successiva ne copre almeno `coverage.sparseUnder`, è sottopunto;
      - il suo zigzag non continua a tutti e due i capi: in quel caso è un ritaglio di qualcosa di più grande (004).

      Le regioni rade cucite di seguito, con lo stesso zigzag, sono una sola (l'anello di 020 era dieci pezzi). Se al passo 3 una regione rada risulta un riempimento, i suoi record tornano servizio. Un satin rado non nasconde il filo di un altro tratto che gli corre sotto: quel filo si vede, non è un tragitto (la spirale di 020 sotto il suo anello).
5. Il resto del tratto (righe singole, punti radi) resta **servizio candidato** per il passo 3, con i suoi record.

Ogni record `stitch` appartiene a una e una sola regione o al servizio (test S.7).

### 2.3 Coperture e servizio (passo 3)

**Coperture.** Ogni regione si classifica con **confidenza** (funzioni a trapezio sui criteri, bordi dalla configurazione) e **adattamento** (`fit`, come prima: il tipo NSD deve poter rifare quella copertura). Dalla bozza 7 l'adattamento si misura sull'**area** e sulla **direzione** rigenerate (§4.9: `check.areaMatch`, `check.directionError`), non sulla distanza dei punti.

| Classe | Criteri |
|---|---|
| `satin` | Meno di `cover.splitShare` (50%) delle passate ha penetrazioni interne. Una passata va da un'inversione all'altra. Il passo, alla fine, sta entro `classify.satin.maxSpacing` (§2.5) |
| `satin` spezzato | Passate con penetrazioni interne e direzione che gira, oppure passate larghe uguali con le penetrazioni interne senza un disegno che si ripete (`cover.latticeShare`, `cover.latticeWidth`: lettere di 018), oppure direzione costante in una sagoma che per almeno `cover.letterShare` (25%) è satin, con passate da bordo a bordo (le più lunghe sotto `cover.rowRatio` volte la mediana: gamba della R di 602). Una sagoma con satin e tatami, ognuno almeno `cover.letterShare`, dà due coperture (pennello di 602). Un'area larga e **frastagliata** è tatami anche se la direzione gira: almeno 100 passate, le più lunghe (90° percentile) almeno `cover.wide` e almeno `cover.unevenRatio` volte le più corte (10° percentile); una foglia stretta cucita a parte accanto resta satin (fronda di 601, caso limite, Signor Poletti 15/12). Con direzione costante, righe interrotte tutte nello stesso punto (entro 0,6 mm da una riga all'altra, cioè senza sfalsamento) sono le passate di un satin, se non superano `cover.maxSatinWidth` (file di verità `satin-spezzato`). Altrimenti resta un satin, con `maxStitchLength` e `splitStaggers` (§2.6) |
| `fill` | Direzione costante entro `cover.fillAngleSpread` (10°) su tutta la regione, penetrazioni interne sfalsate. Altri riempimenti (curvo, contorno…) se la direzione varia con regola: il più vicino, altrimenti tatami con `fill.otherMethod` |
| `running` visibile | Riga singola del servizio candidato che non risponde alle prime tre domande qui sotto: segue un bordo o un disegno, cucita dopo e sopra una copertura, o fuori da ogni copertura (Signor Poletti, 13/12) |
| `unknown` | Nessuna classe con confidenza ≥ `accept` (0,6) e adattamento ≥ `minFit`: si applica la scala (§3.4) |

**Due coperture in una regione** (M4, passo 8, 23/12). Quando una regione si divide in un satin e un riempimento, un pezzo dell'uno che per almeno `coverage.hiddenShare` (90%) sta sotto le righe dell'altro cucite dopo è il suo sottopunto e torna al servizio: è la regola 8 delle regioni (§2.2), applicata dopo la divisione. Causa: in 601 il sottopunto della fronda grande (dal record 8070) finiva nella foglia piccola accanto, cucita nello stesso tratto; dal DST ne usciva un satin finto, dal PES e dal JEF tutta la foglia `manual`. Ora i tre formati danno gli stessi tipi (prova `frond_and_leaf_601`), e in 602 il satin o6 rientra in B.6.

**Dalle righe, non dalle celle** (M5, passo 6, 25/12). Quattro casi in cui la densità sulla griglia non basta e decidono le righe:

- **Satin rado** (018): almeno `coverage.zigzagRows` righe da bordo a bordo, di passo uguale, da `coverage.zigzagStep` a `coverage.zigzagMost`. In `regions.json` ha `rows: true` e non diventa mai un riempimento. Un punto lungo scritto a salti dritti è una passata, non un taglio.
- **Colonna piccola** (barrette di una E, trattino di una G, grazie): sotto `coverage.minWidth`, da `coverage.shortWidth` a `coverage.shortMost`, con almeno `coverage.shortRows` righe regolari. Due cause: era più stretta di 1 mm, oppure il filo che la unisce alla barretta accanto la fondeva in un tratto solo. Usciva punto steso con fiducia 0. Prova `small_letters_are_satins`.
- **Tatami piccolo** (stelle di 3 mm): le righe sono tutte in piano (`cover.levelShare`) e tra una e l'altra c'è un passo corto (`cover.levelSteps`), più corto di 0,6 volte le righe. Un satin torna in obliquo. Causa: in una stella di 3 mm meno di metà delle righe è spezzata e `cover.splitShare` la diceva satin, con passo fino a 2 mm. **Le punte:** righe in piano accanto a una già del riempimento, dove non ce n'è ancora, tornano a lui dal servizio, una dopo l'altra. La prima penetrazione di un tratto non è una riga: viene dal tratto prima, attraverso un taglio. **Il contorno passa per i capi delle righe** (25/12, 606): tra una riga e la seguente la stoffa va da capo a capo, niente mezzo passo in più, perché lì l'ago cade sul bordo; il passo è la distanza media tra le righe. Vale fino a un contorno di `outline.smallRing` (§2.4). La direzione delle righe è la media di quelle entro 10° dalla media di tutte: tre punti di passaggio bastavano a inclinarla. Prove `small_stars_are_fills`, `flag_606_as_drawn`.
- **Tratti a penna** (603): linee avanti e indietro senza un passo che si ripete sono punto steso, non satin.

**Limite noto (25/12):** riempimenti piccoli e radi, §6.

**Servizio** (D7). Ogni parte del servizio candidato, dello stesso filo, si classifica con queste domande, in quest'ordine:

| Domanda | Esito |
|---|---|
| Cucito **prima** di una copertura e **dentro** la sua area? | **Sottopunto** di quella copertura. Tipo dalla posizione attraverso la colonna: entro `service.centerBand` (15%) della larghezza, o entro un filo, dalla linea di mezzo = centrale; entro `service.contourInset` (1,6 mm) dal bordo = contorno; un punto che attraversa almeno `service.zigzagAcross` (30%) della larghezza, in serie = zigzag, solo se le sue punte toccano **tutti e due** i bordi (almeno un terzo per lato: M della copia 3 di 018 e 015, dove un collegamento a zigzag accendeva il sottopunto); sotto un riempimento = sottopunto del riempimento (righe e bordo si distinguono in M4). Un tipo si accende se corre sotto almeno `service.kindShare` (60%) delle passate, il centrale `service.centerShare` (75%). **Solo per il centrale insieme a un altro tipo**, dove il centrale può essere un collegamento, decide il colore: vale se lo hanno tutte le colonne di quel colore che hanno sottopunto; altrimenti, o se attraversa la colonna per arrivare a un riempimento della stessa sagoma, è tragitto. Se sta sotto più coperture, **ognuna** prende l'interruttore (602). Tutti gli altri sottopunti si decidono **colonna per colonna**; solo nel dubbio, tra `service.doubtShare` (40%) e la soglia decide il sottopunto più frequente di quel colore (a pari numero di colonne, quello che copre più area); sotto, il tipo non c'è. Un sottopunto mancante si scrive com'è, senza avviso |
| Da 2 a `service.tieMaxStitches` (8) punti entro `service.tieRadius` (1,5 mm) dall'inizio o dalla fine di un tratto, con almeno un ritorno? Una sola trovata in un file di 5 tratti o più è un caso, non una fermatura | **Fermatura**: c'è o non c'è. Lo stile è quello della macchina (`machine.lockStart`/`lockEnd`, il più frequente nel file); una figura si scrive solo se è chiara (§2.6), mai inventata. Se ne dice **solo lo stile** (23/12). **Le prime e le ultime righe di una colonna corta non sono una fermatura** se dopo (o prima) le righe proseguono uguali per almeno cinque, larghe entro 1,35 volte (25/12: capi più corti fino a una riga in colonne sotto i 10 mm; prova `caps_on_the_last_pass`). **Le passate di un satin non sono una fermatura:** se tutte le passate della «fermatura» sono larghe da 0,65 a 1,35 volte la colonna che segue, sono la colonna. L'ultimo punto, il più vicino al capo del tratto, può essere più corto se restano almeno due passate: è la mezza passata verso il centro che chiude la colonna. Causa: 605, record 8079–8082, tre passate di 3,4–3,5 mm e una di 1,8 in una colonna di 3,5 mm, uscivano come `bowtie` al 307%. Nella raccolta 14 casi in 7 file (003, 004, 006, 007, 506, 601, 605); in 601 il bordo della stella, prima diviso in due satin, è un anello solo. Lo stesso per il **punto triplo**: gli ultimi punti, avanti e indietro come tutti gli altri e lunghi uguale (da 0,8 a 1,25 volte la mediana della linea), sono la linea (513, 514, 009, 601: 2,5 mm in una linea di 2,5 mm, prima `zigzag` al 182%) |
| Va dalla fine di una copertura all'inizio della successiva con lunghezza ≤ `service.linkDetour` (1,5) volte la distanza diretta e sotto `service.linkMaxLength` (15 mm), oppure nascosto sotto una copertura cucita dopo, **di qualunque filo**, oppure sporge dalla sagoma e rientra tra due punti coperti: meno di `coverage.minStitches` punti, non più lungo di `service.linkMaxLength` **e** mai oltre `service.bulgeDepth` (1,0 mm) dalla copertura? Un dettaglio corto che esce di più resta visibile | **Collegamento**: i punti si buttano; resta il tipo di connessione (`link`, `underpath`) |
| Nessuna delle tre | **Punto steso visibile**: diventa oggetto (tabella sopra) |

**Traverse** (Architetto TIMEMACHINE, 22/12, la A piccola di 605). Prima delle tre domande: da 2 a 4 punti dritti avanti e indietro sulla stessa retta (entro 0,2 mm, direzione entro 5°), ciascuno di almeno 1,5 mm, con il punto prima e quello dopo non paralleli (oltre 20°: non sono le ultime passate di un satin), sono **punto steso visibile** se ne resta scoperto un tratto continuo di almeno 1 mm (a più di 0,2 mm da ogni punto cucito dopo nel tratto) e quel tratto non sta nell'area coperta dalla colonna cucita subito dopo (lì è sottopunto). Vale solo per punti che sarebbero servizio: un punto steso resta com'è. Effetto sulla raccolta: la traversa della A di 605 (record 5552–5553), e due scalini di punto triplo di 009 (210–212, 261–263) che univano due righe dello stesso punto triplo, in vista nell'originale. Prova `small_letters_605`.

**Fuori da questo procedimento:** appliqué e schiuma (Signor Poletti, 13/12). Le linee di piazzamento e di fissaggio dell'appliqué non sono servizio: si riconoscono come oggi (tabella «Appliqué» del §2.6).

**Ambiguità che restano**, con criterio, soglia e test:

| Ambiguità | Criterio | Soglia | Test |
|---|---|---|---|
| Sottopunto centrale o punto steso visibile | Prima di una copertura e dentro la sua area è sottopunto; dopo e sopra, o fuori, è visibile | — | C.5 |
| Zigzag di sottopunto o satin rado | Sotto `coverage.minDensity` e seguito da una copertura che lo contiene è sottopunto; sopra la soglia è una copertura (satin rado, metodo `zigzag`) | `coverage.minDensity`; `coverage.sparseStep`, `coverage.sparseRatio` | C.6 |
| Satin spezzato o riempimento | Direzione che gira lungo la regione = satin; costante entro `cover.fillAngleSpread` = riempimento | `cover.fillAngleSpread` 10° | C.7 |
| Satin e tatami dello stesso filo che si toccano | La direzione li separa; chi è cucito dopo sta sopra | `shape.directionBreak` 35° | S.5 |
| Collegamento o dettaglio visibile | Via corta da una fine a un inizio = collegamento; segue un bordo o un disegno, cucito sopra = dettaglio | `service.linkDetour` 1,5 | C.16 |

### 2.4 Forma (passo 4)

**Dalla bozza 7 (D8)** la forma si ricava dalla **regione**, non dalle penetrazioni. La sagoma è il contorno della regione, con i buchi. Le colonne di un satin si separano dove la direzione salta oltre `shape.directionBreak` (35°). Le linee di direzione si prendono dal campo di direzione, poche e solo dove gira oltre `shape.rungTurn` (15°) (la C con circa 3). I passi del satin qui sotto, scritti in M3, restano. Cambia solo da dove vengono i pioli grezzi (passo 1): dal campo di direzione campionato sulla regione, con gli estremi sul suo contorno, e non più dagli estremi delle traversate. Il contorno si semplifica entro `shape.simplifyTolerance` (0,2 mm) e diventa curve con il codice di M3.

**Passo 6 di M5 (25/12).**

- **Righe ai capi.** Il binario arriva alla passata estrema: la prima riga anche quando porta la fermatura (003, 018), le ultime di una punta tronca, a ventaglio o con righe larghe e strette alternate (019, 002, 007, 601). `columns.rowBack`: quanto può tornare indietro una riga che è ancora della colonna. Su 52 colonne inventate dritte, oblique e curve 206 spigoli su 208 stanno entro 0,1 mm (gli altri due, 0,14 mm, in un taglio obliquo). Prove `caps_on_the_last_pass`, `rows_at_the_ends`.
- **Un arco non ha spigoli.** La svolta si cercava tra le corde della spezzata: un arco di raggio 1,5 mm gira circa 42° a ogni corda, e lo spigolo comincia a 30°. Ora due corde di un arco non sono uno spigolo. Nelle lettere inventate gli spigoli falsi sugli archi passano da 57 a 7. Un lato resta dritto se i suoi punti non sporgono almeno metà di quanto sporgerebbe la curva. Prova `no_corners_on_an_arc`.
- **Riempimento piccolo.** Con un perimetro fino a `outline.smallRing` e il contorno disegnato sulle righe vale `outline.smallTolerance`, non `outline.fillTolerance`: 0,35 mm è quanto è larga la punta di una stella di 3 mm. L'ultima riga di una punta è lunga un punto: la punta è dove i due lati si incontrano.

**Linee (D10).** Se la larghezza della regione, misurata lungo la sua linea di mezzo, resta entro `line.widthTolerance` (±0,3 mm o ±15%, il maggiore), la forma è una **linea**:
- satin di larghezza costante, festone, zigzag: satin da linea di mezzo, `stitch.width` = larghezza misurata, metodo `satin` / `eStitch` / `sStitch` / `zigzag`; percorso aperto o chiuso (bordo);
- punto steso e varianti: la linea con la sua varietà (§2.5).

**M3B (16/12):** è una linea la colonna sola nella sua copertura (bordo o fascia), lunga almeno 6 volte la larghezza, con 9 passate su 10 entro la tolleranza e i punti in squadra entro 8° (`shape.lineSquare`) (il Designer cuce una linea sempre in squadra). Le aste delle lettere restano tra due binari, come nelle tavole approvate. Linea e larghezza stanno in `shapes.json` (`line`).

**Denti (16/12, K.5):** un festone (`eStitch`), i denti quadri (`sStitch`) e uno zigzag rado non coprono la stoffa, quindi non sono regioni: si riconoscono dal motivo, tra i punti stesi visibili (`shape::teeth`). Servono almeno `teeth.least` denti, larghi uguali e a distanza uguale lungo la linea di mezzo, nove su dieci. Si scrivono `method`, `width`, `spacing` (sul bordo più lungo **[D]**) e, se il primo bordo è dall'altra parte, `swapRails` **[D]**. Le righe dritte con il ritorno obliquo, anche rade, restano un satin normale tra due binari.

Un percorso solo, invece di due binari. Sotto i 2 mm il Designer non spezza i punti; sopra entra la sua regola dei punti lunghi **[D]**.

**Angoli (D11).** Un angolo vivo è dove la linea di mezzo o il contorno gira di almeno 30° (la stessa regola del Designer, MIN_TURN **[D]**). Negli angoli e nelle punte troppo stretti per la lunghezza del punto il programma d'origine arrotonda o accorcia. Il motore allora **prolunga i tratti dritti vicini fino a dove si incontrano** e mette lì il nodo d'angolo, vivo, senza maniglie. Non segue dove cadono i punti: conta il disegno originario. Il tipo d'angolo si sceglie al passo 5.

- **Punto steso, un disegno** (Signor Poletti, 16/12): i segmenti del punciatore non si recuperano, quindi **ciò che è attaccato è un percorso unico**, cucito com'era, con le linee doppie. Tre regole: (1) una stella (almeno 6 svolte oltre 100°, non più larga di tre quarti del suo punto medio attorno al centro) dentro un percorso più lungo è un oggetto suo; il filo fino a lei e da una all'altra (al massimo 15 mm) è un passaggio in vista, sulla strada dell'originale; (2) quando il percorso rifà lo stesso anello (giri entro 1 mm, anello di almeno il 40% delle linee) ogni linea si disegna una volta sola, e il percorso parte da dove arrivava il filo e ripassa il meno possibile; `repeats` è uguale per tutto, il filo dell'originale diviso la lunghezza del percorso, e l'oggetto porta `routed: true`; (3) un pezzo largo al massimo una volta e mezza le sue fermature non ne ha: è tutto disegno (lentiggini di 603). Lo spessore si uniforma: scelta del Signor Poletti, per poterlo modificare. Il codice è `shape::strokes`.
- **Passaggi in vista** (Architetto TIMEMACHINE, 16/12): un passaggio resta in vista solo dove l'originale lo lasciava in vista e tra i due oggetti non cuciva altro, e corre sulla **stessa strada**, entro `params.linkSameRoad`; una strada nuova non è ammessa, e allora si taglia. Se una retta la rifà è un `join`, altrimenti un oggetto a punto dritto (`recognized: "link"`) con `params.travelObjects` acceso, o un taglio con l'interruttore spento (di base, 22/12; resta `join` dalla fine di un satin, §2.5). Ogni passaggio in vista va nel rapporto delle perdite: codice `link.shownAsOriginal`, con i mm in vista (`shown`).
- **Punto steso:** la linea di mezzo della sua riga, semplificata entro `shape.simplifyTolerance`; gli spigoli restano nodi (D11).
- **Satin** (rivisto in M3 su decisione del Signor Poletti, 05/12: binari come li disegna un digitalizzatore, poche linee di direzione). Ogni coppia di nodi dei due binari è un piolo, cioè una linea di direzione (SPEC §6.2, satin tra due binari); tra due pioli ogni binario è un tratto dritto o una curva di Bézier cubica.
  1. **Pioli grezzi:** gli estremi delle traversate, su un binario o sull'altro secondo la continuità (una traversata lungo il bordo, in una svolta stretta, non scambia i binari).
  2. **Estremi spuri:** in testa e in coda si tolgono i pioli oltre un salto del loro punto medio di più di quattro passi mediani (un tragitto rimasto nella copertura).
  3. **Punti corti fuori:** l'estremo di un piolo che sta dentro la colonna cucita dai pioli vicini, o meno profondo (distanza dall'altro binario) dei pioli da entrambe le parti di oltre 2,5 × `shape.bezierTolerance`, è la fine di un punto corto dell'originale e non un punto del binario: i suoi pioli si tolgono. Il motore di riferimento fa i suoi punti corti. **M3B (tavola dei binari di 602, 15/12):** dove i punti girano di almeno 25° in 24 passate, una passata più corta del 15% delle più lunghe da entrambe le parti è un punto corto; dove l'ago va avanti e indietro entro un quinto della larghezza mentre i punti girano, il binario sta fermo su **un punto solo**, il perno del ventaglio (G e S di 602).
  4. **Spigoli netti:** dove due tratti dritti di un binario (Douglas–Peucker, lunghi almeno mezza larghezza) si incontrano ad almeno `shape.cornerAngle` e l'ago è passato entro 3 × `shape.bezierTolerance` dal punto in cui le loro rette si tagliano, i punti in mezzo diventano quel punto. Due pezzi di lato che proseguono quasi dritti (entro 3°) sono un lato solo. Contano anche gli aghi tolti al passo 3, entro 1,5 × `shape.bezierTolerance`: il vertice interno di un angolo somiglia alla fine di un punto corto (M3B, 16/12, K.7).
  5. **Pioli in squadra:** ogni piolo diventa il medio di due traversate consecutive, così non pende come lo zigzag; il primo e l'ultimo restano il taglio della colonna. Dove i due binari corrono dritti e paralleli per almeno una larghezza, i punti sono in squadra: i pioli dentro la fascia si tolgono e a ogni suo capo va un piolo in squadra dallo spigolo del binario che finisce dopo; un capo che è il taglio della colonna resta il taglio. Nella giunzione di un anello in un angolo, dove il taglio pende oltre `shape.lineAngleTolerance`, accanto al taglio va anche il piolo in squadra. Lo stesso in fondo a un'asta che l'originale cuce in squadra (mediana entro `shape.leanSpread`) e che finisce con un taglio così inclinato: senza quel piolo girerebbe tutta l'asta e non solo la fine (601, record 2312–2388, 40° negli ultimi 2 mm; 23/12). Il ventaglio di un angolo conserva il piolo che dice il vertice esterno (bordo di 701, 16/12). **M3B (tavola dei binari di 612, 15/12):** solo se i punti cuciti nella fascia pendono dalla squadra al massimo di 25° (mediana): un'asta obliqua cucita in orizzontale tiene i suoi punti (X, Y). I due tratti devono stare uno di fronte all'altro (stanghetta e barra della B di 508 no), e la corda di un arco non è un lato dritto (601).
  6. **Pioli tenuti:** da ogni piolo il successivo è il più lontano per cui, tra i due, ciascun binario è un solo tratto (dritto o cubica) con scarto medio ≤ `shape.bezierTolerance` e massimo ≤ `shape.bezierMaxDeviation`, misurato nei due versi (la curva non deve uscire dai punti); la direzione dei punti che il motore di riferimento farebbe (stessa frazione di lunghezza sui due binari) resta entro `shape.lineAngleTolerance` da quella dell'originale; i punti girano al massimo di `shape.lineMaxTurn`. Nessun tratto gira attorno a uno spigolo né passa un piolo in squadra. Un piolo a meno di 0,5 mm dal vicino su entrambi i binari si toglie. **M3B:** due spigoli dei due binari quasi alla stessa altezza (entro un quarto della larghezza e 1,5 mm) sono una coppia, con un piolo solo da spigolo a spigolo (aste sotto le grazie); un piolo senza il quale i lati restano gli stessi e i punti girano meno di 8° si toglie, e un lato dritto resta dritto.
  7. **Curve:** tra due pioli un tratto dritto se basta, altrimenti la cubica con le tangenti del binario; dove il binario prosegue liscio (meno di `shape.cornerAngle`) le due curve hanno la stessa tangente.

  8. **Giunzioni tra colonne:** superato in M3B dai gruppi «Dividi e dirigi» (sotto): le colonne restano come sono cucite e l'incontro lo dicono tagli e punte.
  9. **Anelli** (Signor Poletti, 07/12: il bordo dello scudetto e le lettere chiuse). Una colonna che torna sul suo primo piolo è un anello: un piolo successivo a meno di `shape.joinDistance` dal primo, su entrambi i binari, dopo che la colonna si è allontanata dal primo di più di due volte quella distanza (una colonna corta con i due tagli vicini non è un anello). I pioli da lì in poi ricuciono l'inizio e si tolgono; i due binari si scrivono **chiusi** (`closed: true`), senza taglio, con il primo nodo dove il ricamo parte. Un anello non entra nelle giunzioni del punto 8. NOVAstitch Designer (cli-v0.5.0) cuce un satin a binari chiusi come un giro intero che parte e finisce al primo nodo.

  I pioli tenuti vanno in `geometry.rails`, i binari con le maniglie in `paths` (anticipato da M5 per il satin), e il `.nsd` li scrive così. Lo scarto dichiarato è quello delle penetrazioni dei binari dalle curve.
- **Contorno pulito** (M3B, tavole del 15/12; `shape::outline`). Il contorno si appoggia sulle **penetrazioni** lungo il bordo dipinto (entro 0,35 mm), non sulle celle della griglia.
  1. **Spigolo:** il bordo gira di almeno 60° in 1 mm (meno nei contorni sotto 14 mm di giro); oppure è una piega netta di 50° che non continua a girare; oppure una piega di 30–60° accanto a un lato dritto di almeno 3 mm. Pieghe dolci che continuano a girare sono una curva (manico di 602), e una sola piega dolce in un anello non è uno spigolo.
  2. **Dove sta lo spigolo:** nel punto d'incontro dei due lati prolungati (D11). Se tra due lati dritti mancano le penetrazioni si ricostruisce, anche quando le righe di un riempimento lo saltano (501); se l'ago segue un arco, con almeno due penetrazioni fuori dalle due rette, lo stondo resta (604).
  3. **Lati:** dritti se nove penetrazioni su dieci stanno entro 0,15 mm dalla retta (0,2 sui lati con almeno 40 penetrazioni) e il mezzo non è incurvato. Su un lato lungo lo scarto ammesso è 1,5 mm ogni 100, e verso una punta che gira di almeno 110° gli ultimi 2 mm non contano: il programma d'origine la arrotonda (stella di 601); un tratto dritto di almeno 3 mm da uno spigolo, o di 8 mm in mezzo a una curva, finisce in un nodo. Il resto sono cubiche entro 0,2 mm (`shape.simplifyTolerance`), 0,35 mm per un riempimento, il cui bordo va a gradini con la fine delle righe.
  4. **Cerchi** (M4, Signor Poletti 22/12: «i cerchi e gli anelli devono diventare cerchi»). Un contorno senza spigoli che sta tutto entro la tolleranza del contorno (0,35 mm per un riempimento, 0,2 per il resto) dal cerchio dei minimi quadrati è quel cerchio: quattro nodi sui quadranti, maniglie a 0,5523 del raggio, nello stesso verso del contorno (un buco resta al contrario). Prima i cerchi di 503 e 505 erano curve a 2–4 nodi irregolari, entro 0,22 mm dal cerchio. Sulla raccolta: 503, i due anelli di 505 e un disco di 020 e 021. Prova `circles_are_circles`.
- **Colonne di una copertura satin** (M3B, tavole del 15/12; `shape::columns`). Le dice la cucitura, passata per passata (una passata va da un bordo all'altro):
  1. una colonna finisce dove la direzione salta oltre `coverage.directionBreak` (un ventaglio che gira poco per volta non è un salto: la L di 507 è una colonna); dove la cucitura torna indietro su sé stessa con la stessa direzione dei punti (le gambe della A), o girando di oltre 35° con una o due passate di passaggio (braccio e gamba della K di 612); dove la interrompe un tragitto, cioè passate che avanzano molto più delle **vicine** (non della mediana della colonna: negli angoli cuciti con punti alternati lunghi e corti tutti i mezzi saltano, punte della stella di 601);
  2. due pezzi sono **una colonna** se i capi si toccano (entro 1,5 mm) e proseguono l'uno nell'altro, con un'apertura di almeno 155°, o 140° se i bordi combaciano entro 0,5 mm: grazie e aste cucite in due metà (612), pancia della B (509, 605). Contano le ultime quattro passate di ogni capo, perché l'ultima può essere quella corta. Bastano punti paralleli (entro 10°), bordi entro 1 mm e colonne che partono da parti opposte, anche in una curva stretta (614). Una **punta cucita a parte** (meno di 10 passate, più corta che larga) non ha una direzione da confrontare: è della colonna se le sue righe sono parallele (entro 10°), combaciano entro 0,5 mm e proseguono oltre il capo (M4, passo 8: la foglia di 601 dal record 8530, 6 passate larghe 3,1 mm e lunghe 1; 020 e 021 o5; prova `frond_and_leaf_601`). Un capo finisce al **mozzicone** (sotto 0,4 volte le righe) se dopo il filo torna indietro: è l'uscita, e contata come righe rovescia il verso di quel capo (prova `a_serif_in_two_halves`);
  3. poche passate che tornano sopra una colonna sono di quella colonna;
  4. uno zigzag con meno della metà delle passate, lungo una colonna cucita dopo, è il suo sottopunto (510); lo è anche quello che corre sotto più lettere di seguito, se nove passate su dieci stanno sotto righe cucite dopo e fitte almeno il doppio (020);
  5. due pezzi separati da un'altra colonna che passa **attraverso** il punto d'incontro non si uniscono: la X è una colonna o tre, mai due (612, 614). Sotto 1,5 mm di larghezza si uniscono: solo lì il doppio spessore non dà fastidio;
  6. la prima e l'ultima passata di un pezzo, che cominciano o finiscono in un buco del sottopunto, sono della colonna se la attraversano come le vicine (grazie di K, P, Y di 612); una colonna che parte una riga più dentro, va al bordo e torna, comincia dal bordo (B);
  7. **fino all'ultima riga** (Architetto TIMEMACHINE, 24/12): dopo l'ultima passata, un punto che torna indietro su quella, avanza come una riga (`columns.rowStep`) ed è largo quanto dice il restringersi della colonna (`columns.rowShare`) è ancora una riga, al massimo quattro per capo. Causa: le punte che si stringono erano prese per l'inizio di un tragitto (ciuffi di 012, stella di 019). Accanto a un'altra colonna dello stesso pezzo valgono solo le righe intere: le corte sono l'angolo della lettera. Un punto più corto o più lungo è l'uscita verso l'oggetto dopo, e non allunga il binario (gamba della A di 614): lì `end` è l'ultimo buco dell'ultima riga (§2.5). Prova `a_column_goes_to_its_last_row`.
     - *Tre correzioni alle curve dei binari* trovate guardando le stesse righe: un punto è corto solo se è più corto dei vicini, non perché i due binari si avvicinano di capo (stella di 019); un tratto dritto che lascia fuori un buco di più di metà di `shape.bezierMaxDeviation` diventa curva se così lo scarto si dimezza; una linea di direzione inutile si toglie solo se i lati restano dritti entro la stessa metà (0,15 mm), o entro 0,3 mm se lì girano meno di `shape.idleTurn` (prima bastavano 0,3, e gli archi piccoli di 012 diventavano spigoli).
- **Riempimento:** la sagoma è il contorno della regione, con i buchi (D8). Le sezioni di uno stesso riempimento cucite nello stesso tratto, o in tratti diversi dello stesso filo che si toccano, si uniscono. (Fino alla bozza 6: unione delle strisce delle righe con `i_overlay`; resta come controllo.)
- **Manual:** le penetrazioni così come sono.
- **Bézier (M5) per il punto steso** (`shape::line`). La linea diventa curve con il minimo dei nodi, e nessun buco dell'originale ne dista più di `shape.bezierTolerance` (0,1 mm, qui scarto **massimo**).
  1. *Spigoli:* restano nodi senza maniglie. È uno spigolo una svolta da `shape.sharpAngle` (60°), o da `shape.cornerAngle` (30°) se i punti accanto non continuano a girare dalla stessa parte: una curva stretta sì.
  2. *Pezzi:* da ogni nodo il più lungo che regge, dritto se basta, altrimenti cubica con la tangente comune ai due pezzi.
  3. Se le curve non tolgono nodi, l'oggetto tiene la sua spezzata. La spezzata resta in `geometry`, le curve vanno in `paths`.

  Misura sulla raccolta: 8211 nodi → 6381; 80 oggetti su 216 calano, nessuno cresce. Il grosso di quelli che restano sono spigoli veri (703, 603, 004). Spirale di 020 e 022: 518 → 127. Prove F.5 `f5_circle_in_few_nodes`, `corners_stay`.
- **Bézier per il riempimento:** i contorni sono già curve (sopra, «Contorno pulito»), entro 0,35 mm perché il bordo va a gradini con la fine delle righe.
- **Maniglie** (Architetto TIMEMACHINE, 24/12): nessuna maniglia è più lunga della corda del suo tratto, in nessuna forma. Oltre, passa il nodo opposto e la curva torna indietro (605 o14, una puntina). Se la curva non ci sta, si aggiunge un nodo. Nella 0.4.0 erano 27 tratti, quasi tutti dove il binario sta quasi fermo; ora nessuno. Prova `no_handle_past_the_node`.
- **Lo scarto si guarda anche tra un punto e l'altro** (`geom::strays`). Causa: 019 o63, 27 vertici, la curva sporgeva di 5,1 mm in mezzo a due vertici lontani 32 mm. Tra due buchi si ammette solo la freccia dell'arco, ricavata dalla svolta più piccola ai suoi capi. In 019 il filo in vista in più passa da 313 a 2 mm. Prova `outline_between_its_points_019`.

Ogni forma dichiara quanto la sua area e la sua direzione rigenerate coincidono con la regione (§4.9). Lo scarto dalle penetrazioni (`deviation`) si riporta, non decide (D6).

**Passaggi come oggetti: spenti di base** (`params.travelObjects`, Signor Poletti, 22/12). Quanto segue sui passaggi nascosti e in vista vale solo con l'interruttore acceso; spento, il collegamento è un `join` dritto e nascosto, un `join` dalla fine di un satin sulla strada dell'originale, o un taglio; e l'uscita a metà colonna resta solo dove il pezzo seguente comincia sulla colonna stessa.

**Ordine e collegamenti (fatti [D], Architetto NOVASTITCH 16/12, r-motore `d22f232`; provati con cli-v0.5.0).** Un satin a due binari entra dal capo più vicino a `start` ed esce dall'altro, salvo `centerWalkRepeats` dispari, che il motore non scrive (23/12): le passate del centrale le decide il Designer, e il motore conta sulle sue due predefinite; un anello esce da dove entra. Con `start` scritto il satin non si gira verso gli oggetti vicini. Un `join` è sempre una linea retta e può vedersi. Perciò il motore scrive `start` ed `end` al centro dei due capi (entro 1 mm), sceglie per ogni tratto i versi che chiedono meno tagli, e dove la retta si vedrebbe aggiunge un oggetto a punto dritto che corre sotto ciò che si cuce dopo; senza una strada nascosta, rasafilo. **Uscita a metà colonna** (Architetto TIMEMACHINE, 17/12; cuce così il CLI da cli-v0.7.0): quando il pezzo seguente della stessa lettera comincia sopra la colonna di quello in corso (la grazia e la sua asta), `end` va lì, al centro della riga, e il collegamento è un `join`. Se comincia fuori ma l'originale ci arriva passando sotto ciò che si cuce dopo, il filo esce dalla riga da cui la strada nascosta è più corta, e il tratto è un oggetto a punto dritto come gli altri passaggi nascosti. Un anello non ha uscite a metà. **Non sul capo d'ingresso (24/12, 601):** se `end` sta sul capo da cui la colonna comincia, o fuori dalla colonna, il CLI lo ignora ed esce dal capo opposto, e il `join` attraversa il disegno in vista (provato: a 0,3 mm ignorato, a 1,0 rispettato). L'uscita sta almeno 1,1 mm dentro, se di lì il pezzo seguente è entro 2 mm; altrimenti si cerca un'altra strada o si taglia. Con un CLI precedente il satin esce dal capo. In 612 i tagli passano da 57 a 23, quanti ne ha l'originale contati allo stesso modo. **Eccezione (22/12, 002 o3):** se l'originale esce proprio sul capo (entro 1 mm) e lontano dall'inizio seguente (oltre 2 mm), e torna sopra la colonna con un punto suo, l'uscita è il capo e il collegamento quel punto; a metà colonna solo se dal capo non c'è collegamento, piuttosto di tagliare. L'uscita dell'originale è la fine del suo ultimo tratto lungo cucito prima dell'oggetto seguente; con l'uscita a metà, il CLI cuce l'ultimo tratto al contrario, e su una colonna di 1 mm le righe girano di 13°. Per i passaggi in vista vedi §2.4, «Passaggi in vista». **Gruppi «Dividi e dirigi» (Signor Poletti, 16/12, tavole di 508 e 612):** le colonne di satin dello stesso tratto che si incontrano sono una lettera e vanno in `nova.splitGroups`. Le colonne non cambiano: il gruppo serve a modificare la lettera.
  - *Sagoma* (`source`): l'unione delle colonne, con i buchi; gli spigoli e le curve sono quelli delle colonne.
  - *Tagli*: il capo di una colonna contro il fianco di un'altra, o contro il proprio (l'occhiello della R di 003), dà un taglio lungo quel fianco. I capi delle linee stanno sulla curva, non sulle corde con cui la si campiona (con 16 corde la V di 018 era a 0,024 mm). Due metà che si incontrano sotto una terza colonna (X di 612) si fermano ai fianchi di questa, che resta intera.
  - *Punte*: due capi nello stesso angolo restano interi uno sull'altro (A, V, N; la grazia della C): una linea in `laps`, non un taglio, dal vertice interno a quello esterno. In un angolo largo (da 80° circa) i due capi devono coprirsi per almeno 0,6 larghezze al quadrato; se nello stesso posto finisce una terza colonna, o la linea non si trova, sono tagli (la T fatta di due mezze traverse).
  - *Pezzi corti* (le B di 605, 22/12): se il pezzo ospite non ha fianchi vicini al capo che lo tocca, il taglio è quel capo, purché stia entro `groups.touch` dall'ospite. Due capi che si toccano solo sul bordo non hanno linea: bastano se fra gli stessi due pezzi c'è già un taglio.
  - *Tagli a 45°*: due colonne che finiscono a punta una accanto all'altra si incontrano lungo il fianco; la fessura fra le due è della sagoma.
  - *Valori*: densità e sottopunti della colonna più lunga; `overlap` misurato ai tagli, almeno `groups.overlap`; inizio della prima colonna e fine dell'ultima; `underlay` `"first"` se almeno due colonne hanno un sottopunto e almeno `groups.underFirst` (95%) dei punti di sottopunto di tutta la lettera sono cuciti prima della prima copertura, altrimenti `"perPart"`. Prima bastava un frammento dopo una copertura a dire `"perPart"`: in 612 lo decidevano due punti (record 17703–17704) a 1,6 mm dal bordo, e il DST dava 7 gruppi `"first"`, il PES 8. Misurato su 118 gruppi: in 611, 612 e 614 la quota è almeno il 97%, in 613 al massimo il 64%, e tra 88 e 97% non c'è nessuno. Ora DST, PES e JEF di 612 danno 21 su 21 (prova `underlay_says_only_its_kind`).
  - *Sottopunto a contorno:* se l'originale lo cuce colonna per colonna, anche lungo i fianchi interni, è un parametro di ogni colonna (`contourUnderlay`): così è in tutti i gruppi misurati della raccolta. `contourUnderlayIds` si scrive solo quando l'originale cuce un contorno unico intorno al gruppo, che allora è un oggetto suo: caso di M4.
  - Se la sagoma non si chiude, o un incontro non dà una linea, il gruppo non si scrive e le colonne restano separate.

  **Lato di partenza (16/12):** il Designer cuce una passata lungo i pioli e il ritorno obliquo di una riga; il motore ordina i due binari in modo che l'obliqua penda dalla parte dell'originale (nei satin sotto i 2 mm sono oltre 10°). Un rasafilo aggiunto porta la fermatura da tutt'e due le parti. Dal 16/12 è nel passo 5 della catena (`params::order`); le coppie possibili di inizio e fine stanno in `shapes.json` (`ways`).

**Niente buchi (16/12).** Se oltre il 10% del filo di una copertura resta a più di 0,6 mm dalle passate delle sue colonne, la copertura resta un `manual`: meglio i punti com'erano che un pezzo di disegno perso (corona di 013).

### 2.5 Parametri (passo 5) e ordine

**Capi, unioni e tagli (24/12, obiettivo concordato, §0.1; misura in corso).** Due scelte in configurazione, che si misurano insieme:

- `params.route`:
  - `"original"` (di base): verso di ogni oggetto, unioni e tagli come nell'originale. `join` solo dove l'originale andava dritto da un oggetto all'altro, entro `params.linkSameRoad`; da o verso un satin entro mezza passata (almeno 1 mm), perché l'originale può uscire da un angolo e il punto scritto stare sull'altro. Rasafilo dove l'originale taglia. Un passaggio che non è un punto dritto non si scrive, in vista o nascosto: né `link` né taglio, decide il Designer (Signor Poletti, 25/12; `params.trimHidden` acceso rimette il taglio dove il passaggio era nascosto, com'era fino al 24/12: 188 tagli, nessuno dei quali nell'originale); Nessuna uscita a metà colonna e nessun oggetto di passaggio: `params.travelObjects` e `params.linkInSight` non contano;
  - `"fewerTrims"`: la rotta della 0.4.0, versi e unioni che chiedono meno tagli (§2.4).
- `params.ends`:
  - `"needle"` (di base, Signor Poletti, 25/12): i capi veri. Satin: il primo e l'ultimo buco della copertura, sul binario da cui parte e su cui finisce; dopo una fermatura il primo buco è l'ultimo della fermatura (quello dopo sta già dall'altra parte, o a metà colonna in un satin spezzato). Punto steso: i capi della sua linea. Riempimento: la prima e l'ultima penetrazione, con sottopunto e fermature. I collegamenti non sono l'oggetto e non contano;
  - `"middle"`: il centro del capo della colonna, come nella 0.4.0.
  - `"slant"` (di base solo il 24/12): come `"needle"`, ma se il punto cadrebbe sul binario che rovescia la pendenza, `start` passa sull'altro binario allo stesso capo. Causa: da cli-v0.7.1 il Designer comincia dal binario dove sta `start`, qualunque sia l'ordine dei due, e cuce la prima passata in squadra e il ritorno obliquo (sotto); se l'originale partiva con la passata obliqua, le righe pendono dall'altra parte. Sposta 255 `start` su 773. Con `"needle"` 38 satin in più passano la soglia della direzione (cli-v0.7.1-prova-strumenti.5.1): è il limite accettato del §0.1.

**Controllo finale (25/12).**

- **Limiti del satin.** Le soglie valevano solo nella classificazione a punteggio: una colonna nata dividendo una copertura le saltava, e il passo si misura solo alla fine (018 aveva satin a passo 4,3 e 10,5 mm). Ora ogni satin, comunque sia nato, sta entro `classify.satin.maxSpacing` e `maxWidth` (larghezza mediana); altrimenti `manual`, con `satin.overLimits`. La soglia passa da 1,0 a 1,1 come `coverage.zigzagMost`: la A di 004 ha 1,05.
- **Passo dei satin frastagliati.** Per una colonna in più pezzi il passo viene dalle righe lungo la colonna spianata, con l'inclinazione misurata sui binari spianati e non tra le punte.
- **Angolo di un riempimento:** quello della maggioranza del filo delle righe di almeno 1 mm (entro 0,5°).
- **Fiducia dal filo.** Filo che i parametri stenderebbero (satin: riga per riga; riempimento: area diviso `rowSpacing`; punto steso: lunghezza per i giri) contro il filo dei record propri. Se il rapporto, in un senso o nell'altro, supera `params.threadDoubt` (1,35) e lo scarto `params.threadSlack` (10 mm), la fiducia scende sotto `accept` con `threadMismatch`; oltre `params.threadManual` (2) l'oggetto è `manual`. Tarate sulla raccolta: i satin stanno a 0,99. Su 1110 oggetti 26 hanno l'avviso (15 satin, 6 punto steso, 1 riempimento) e 4 di loro sono `manual` (010 r1072, 012 r1204, 019 r6476, 601 r11829). È un controllo leggero: quello vero, ricucendo, lo fa il Designer.

**Da dove comincia un satin (comportamento del motore NOVAstitch, non regola del formato `.nsd`; confermato dall'Architetto NOVASTITCH il 24/12, vale per tutta la 1.0) [D].** Si comincia dal binario dove sta `start`, qualunque sia l'ordine dei due in `paths`; senza `start`, dal primo binario. L'andata è in squadra, il ritorno obliquo. Un altro programma può cucire le righe in altro modo. Oggi non c'è un campo per dire «comincia con la passata obliqua»: NOVASTITCH lo valuta dopo la 1.0, insieme all'avanzamento diviso fra le due gambe dello zigzag (B.7, §4.9). Fino ad allora il motore scrive il buco d'inizio vero, e quale passata avanza nella sua chiave (`firstPass`, §2.7).

**`end` di un satin (regola di NOVASTITCH, 24/12) [D].** «`end` su un capo del satin, spigoli compresi, è esatto. Se l'ultima passata arriva sull'altro spigolo, il Designer aggiunge un punto lungo l'ultima riga fino a `end`. Vale per i satin normali, non per bisatin, multicolonna, schiuma e festone.» Da cli-v0.7.1-prova-strumenti.5.1 è esatto in tutto il capo, anche tra i due spigoli, spezzato o no, con o senza sottopunto; con un sottopunto il Designer mette un buco su `start` prima di cominciarlo. Su 773 satin i capi cuciti a oltre 0,3 mm da quelli scritti passano da 148 (.4.1) a 17: 7 di satin corti (sotto 2,5 mm), 3 anelli, 2 con `end` sul binario prima del capo, 2 spezzati, 1 che ripassa su sé stesso, 2 `start`. Sono limiti del CLI: il motore non cambia. Le distanze si misurano dall'origine del documento, mai dal primo punto cucito.

**`end` di un satin sull'ultima riga (Signor Poletti, 24/12).** Se l'ultimo buco sta fuori dalla forma oltre `params.endOutside` (0,3 mm), è già il primo punto del filo che va all'oggetto dopo: `end` è l'ultimo buco dell'ultima riga (`rows` in `shapes.json`). Il collegamento si decide ancora dal buco d'uscita, come se `end` fosse lì. *Causa:* deciso dall'ultima riga, la strada comincia con una piega, il motore non la vede più dritta e toglie il `join`; allora taglia il motore (`trimAfter`) o il Designer (collegamento libero oltre `trimDistance` 10 mm, oppure oltre `sewThrough` 3 mm e non coperto). *Numeri (.4.1):* 87 satin; tagli 754 → 757, satin 92,0% → 91,6%, filo in vista in più invariato (719 mm); con il collegamento deciso dall'ultima riga i tagli erano 808. Vale con `params.route` `"original"`.

**`start` di un satin sulla prima riga (Signor Poletti, 25/12).** La stessa regola all'altro capo: se il primo buco sta fuori dalla forma oltre `params.startOutside` (0,3 mm) ed è l'ultimo del filo che arriva, `start` è il primo buco della prima riga; il collegamento si decide ancora dal buco d'arrivo. *Eccezione:* se uno dei punti saltati è largo come uno dei due seguenti (tra 0,75 e 1,35 volte) è una riga che manca alla forma, non filo, e `start` resta sul buco. *Numeri:* 7 satin (009 record 942, 011 e 015 1145, 015 1484, 601 5660, 10877 e 11563), spostati di 0,4–1,5 mm; i `join` sono gli stessi. 601 record 10655 resta: è una prima riga più larga, come 010 record 1196. In 011 e 015 il Designer aggiunge un taglio, perché il tratto libero passa da 3 a 3,9 mm (`sewThrough`). `rows` comincia dal primo dei tratti lunghi, non da un avanzo cucito prima (015). Prova: `a_satin_starts_on_its_first_row`.

**Due bracci tagliati in obliquo (25/12, `mitred`).** Le ultime passate prima del vertice, sotto 1 mm, erano prese per un collegamento, e i due binari si fermavano a 0,8–1,7 mm dal vertice (60°, 90°, 120°). Ora il passo 3 le dà ai due bracci se le ultime sei righe di ognuno si accorciano con lo stesso passo e quelle in mezzo proseguono così fino a zero (12 record al massimo, entro 0,35 mm); il passo 4 le tiene come punta della colonna. I binari arrivano a 0–0,45 mm dal vertice. Nella raccolta cambia un solo satin, la punta di 612 record 16911. Prova: `mitred_arms_reach_the_corner`.

**`start` ed `end` di un punto steso (regola concordata il 24/12) [D].** Su un capo vero della linea sono quel capo. In mezzo, a pari distanza, `start` prende il primo passaggio ed `end` l'ultimo. Sullo stesso capo sono andata e ritorno. Così da cli-v0.7.1-prova-strumenti.4.1; nella build di prima si prendeva sempre il primo passaggio, e una linea che ripassa sul suo arrivo si cuciva in parte due volte (514, 019 dal record 81003).

Nel satin il capo è quello della copertura e non del sottopunto. Causa: il sottopunto comincia dentro la colonna, e con un inizio interno il Designer spezza la copertura in due (S/E interni **[D]**). Scritto lì direbbe un inizio in mezzo alla colonna che nell'originale non c'è.

Gli oggetti escono **nell'ordine di cucitura** della loro copertura. Per il satin e il riempimento conta il pezzo che resta sopra: l'ultimo dei suoi tratti lunghi, cioè di almeno metà del più lungo (17/12). Un'asta di 612 comincia con un avanzo di sottopunto, o con metà delle righe, prima delle sue grazie: la prima penetrazione la metteva davanti a loro, e il filo si doveva tagliare. La fascia di 604 ha il sottopunto cucito a pezzi strada facendo: l'originale la cuce per ultima, sopra la croce, e usciva per prima (23/12).

**Varietà (D9).** Nel file non si scrive il nome della varietà ma i suoi parametri **[D]** (risposta di NOVASTITCH, 13/12): tatami `lengthPattern`, `offsetPattern`, `lengthRange`, `offsetRange`, `seed`; satin i corrispondenti `split…`, `randomSeed`, `bisatin`. Il motore scrive solo i parametri che riconosce con sicurezza. Se non riconosce niente non ne scrive nessuno: è la varietà «normale», e il resto lo sistema l'utente. Il punto steso non ha varietà nel Designer: si scrive la lunghezza misurata, arrotondata a 0,1 mm, e il triplo o il bean solo se sono chiari.

**Come si riconosce (M5, passo 2; `params::variety`).** Il Designer mette le penetrazioni interne su un reticolo: lunghezze a turno lungo la riga, ogni riga spostata di una quota della loro somma **[D]**. Il motore fa il percorso inverso, dopo l'ordine, perché un satin conta dal binario da cui comincia:
1. *righe:* nel tatami lungo la sua direzione; nel satin ogni passata, dal binario di `start`;
2. *lunghezze:* la sequenza più corta (fino a 4) che si ripete in almeno `params.varietyShare` (90%) dei posti, entro `params.varietyNear` (0,15 mm; una volta e mezza tra due punti, per la griglia del DST);
3. *sfalsamento:* dove comincia la sequenza in ogni riga, e ogni quante righe (fino a 8) torna. Passi uguali → `staggers` o `splitStaggers`; altrimenti `offsetPattern` o `splitOffsetPattern`;
4. *a caso:* se nessuna distanza riporta le righe in fila, `offsetRange`; se le lunghezze non hanno ordine né una misura attorno a cui si raccolgono, `lengthRange`. Con avviso `fill.irregularPattern` o `satin.irregularSplit`;
5. nel dubbio niente: resta la varietà normale (`variety.generic`).

*Limiti.* Da quale riga comincia lo schema non è nel file. In un satin stretto la sequenza si vede solo fino al bordo: il resto manca (`[5, 3, 2]` in una colonna di 7 mm dà `[5]`, e ricucito dà gli stessi buchi); con lunghezze e sfalsamento insieme in una colonna di 10 mm non si scrive. Una colonna **dritta** con punti sfalsati a passi uguali è identica a un tatami stretto e resta tatami (§2.3).

*Misura.* Varietà note cucite dal Designer: tatami 52 su 52 (4 angoli); satin curvo 33 su 39 con gli stessi parametri, altri 3 con gli stessi buchi una volta ricuciti (99%), 1 con l'intervallo tagliato dalla larghezza. Raccolta: nessun tatami ha una varietà; quattro satin di 018 e uno di 019 sono spezzati a caso. Prove `varieties_as_drawn`, `varieties_of_the_collection`; verità `varieta-*`.

**Angoli (D11).** Il tipo si legge dalla disposizione dei punti nella zona dell'angolo: taglio diagonale = `mitred`, una gamba che passa sopra la fine dell'altra = `capped`, le due gambe sovrapposte = `overlap`, altrimenti `normal`. Si scrive `SatinParams.cornerStyle` con il tipo più frequente del satin, **sempre esplicito**, anche `normal`. Gli angoli diversi vanno in `Node.corner`, sul nodo d'angolo: del primo binario per i satin a due binari, del percorso per quelli da linea di mezzo. Il motore non scrive mai `free`.

*Stato in M3B (16/12, schema di `main` con la PR #23).* In una colonna sola i punti girano attorno all'angolo, quindi i suoi angoli sono `normal`: una linea di direzione va dal vertice interno a quello esterno **[D]**. Gli altri tre tipi tagliano la colonna o ne sovrappongono le braccia: sono colonne separate, e il tipo è scritto nel loro gruppo (sotto). Perciò `cornerStyle` è `normal` in ogni colonna (M4, passo 8, 23/12). Prima, quando i due bordi giravano troppo lontano l'uno dall'altro, il campo mancava, con `corner.styleUnknown` (23 satin). Il Signor Poletti li ha visti tutti: sono **curve**, senza angolo. La misura lo conferma: da una passata alla vicina i punti girano al massimo di 17°, mentre oltre `coverage.directionBreak` (35°) la colonna si taglia; in una colonna sola un angolo non chiaro quindi non esiste. Prova `corner_styles_are_written`.

**Gli stili nei gruppi (17/12).** Chi cuce non legge `cornerStyle`: gli angoli si cuciono dalle loro linee **[D]** (schema dello standard, `CornerStyle`). Il motore fa il percorso inverso e legge il tipo dalle linee del gruppo:

| Linea del gruppo | Tipo |
|---|---|
| taglio dal vertice interno a quello esterno, fra due colonne che finiscono a punta | `mitred` |
| taglio dal vertice interno a un punto dove l'altro bordo tira dritto, con lo spigolo esterno entro due lunghezze del taglio | `capped` |
| linea in `laps` | `overlap` |
| linea di direzione dal vertice interno a quello esterno | `normal` |

Un vertice è interno o esterno se il bordo della sagoma, guardato da 0,3 a 0,6 lunghezze della linea per parte, gira almeno 30° in dentro o in fuori; i due devono girare dello stesso angolo entro 35°. Due vertici interni sono una colonna contro il fianco di un'altra (una T, una grazia, l'incrocio della X): non è un angolo. Il tipo più frequente va in `splitGroups[].stitch.cornerStyle`; un angolo di tipo diverso porta `Node.corner` sul nodo della sagoma (`source`) più vicino al suo vertice **interno** (NOVASTITCH, rev 2205, `corners.ts`). Uguale al gruppo: nessun campo. Per un satin solo vale lo stesso, sul nodo del satin. Prova: `satin-scala-eccezione` (tre angoli `mitred`, `capped`, `mitred`). Senza angoli resta quello della colonna più lunga.

**Fermature** (Signor Poletti, 23/12). Come per il sottopunto, nel file va il tipo: `ties` dice a quali capi, `lock.start`/`lock.end` (o `machine.lockStart`/`lockEnd`) quale stile. Nessuna scala e nessuna lunghezza, né nell'oggetto né in `machine`: valgono quelle del programma. La scala serve solo dentro il confronto con le figure (§2.6) e non esce dal passo 3.

**Compensazione.** Forme e binari si ricavano dalle penetrazioni, quindi la compensazione d'origine è già dentro la forma: si scrive `pullComp = 0`, `pullCompPct = 0`, `expand = 0` e si dichiara l'approssimazione `compensation.inShape`. Perché un preset tessuto non aggiunga altra compensazione (D1 → a, 04/12), ogni oggetto riconosciuto ha in `nova.edited` i parametri di compensazione del suo tipo: satin `stitch.pullComp`, `stitch.pullCompPct`; riempimento `stitch.pullComp`, `stitch.expand`; un satin a due binari con valori propri sul secondo binario anche `stitch.secondRail.pullComp`, `stitch.secondRail.pullCompPct` (nomi confermati da NOVASTITCH, RD5). Un `manual` non ne ha.

### 2.6 Tabella di corrispondenza

Colonna «NSD»: nomi dello schema di NOVAstitch Designer al commit `b8c786a` **[D]**. L'Architetto NOVASTITCH ha confermato i valori **[D]** il 04/12 (RD2), con tre correzioni già riportate qui: la distanza del satin si misura sul binario più lungo; lo zigzag di sottopunto ha in una passata una punta ogni `zigzagUnderlaySpacing` sullo stesso lato, e dopo andata e ritorno una ogni metà; l'ordine dei sottopunti dipende da `centerWalkRepeats`. Le distanze di satin e zigzag sono moltiplicate per la densità del tessuto e del filo: con `cotton` e filo 40 il fattore è 1 (§1.3). Colonna «Conf.»: come si calcola la confidenza oltre ai criteri del §2.3.

**Dalla bozza 7 (D7)** le righe di fermature, sottopunti e collegamenti si usano solo per scegliere il **tipo** e il parametro NSD. Dove passano i punti non conta, e una figura di fermatura si scrive solo se è chiara.

**Fermature** (`locks.rs` **[D]**: la mezza fermatura va avanti e indietro di mezzo punto lungo il percorso, con la lunghezza presa dal primo punto e limitata a 0,5–1,5 mm; l'avanti-indietro usa `lockLength`, predefinito 0,7 mm; le altre sono figure scalate in percentuale e girate lungo il primo punto).

| Nel DST | NSD | Approssimazione dichiarata (oltre a `service.sizeNotKept`, una volta per file) | Conf. |
|---|---|---|---|
| Penetrazioni allineate al primo punto, profilo 0 · ½ · 1 · ½ · 0 di una lunghezza l | `halfStitch` se l è quella che il motore ricava dal primo punto (0,5–1,5 mm) entro `classify.tie.lengthTolerance`; altrimenti `backForth` (06/12); la lunghezza non si scrive (23/12) | — | Scarto dal profilo |
| Profilo a · 2a · a · 0 lungo il percorso | `backForth` | — | Scarto dal profilo |
| Piccola figura non allineata | Lo stile più vicino tra `arrow`, `bowtie`, `cross`, `star`, `simple`, `triangle`, `zigzag`: confronto delle penetrazioni con ogni figura, normalizzate in posizione, rotazione (sul primo punto) e scala. Distanza media sotto `tie.shapeMatch` (0,35, relativa alla dimensione). La scala serve solo a questo confronto e non si scrive (23/12) | `tie.nearestShape` con la distanza | 1 − distanza |
| Pochi punti avanti e indietro irregolari (per esempio «tre punti piccoli») | `halfStitch` o `backForth`, il più vicino | `tie.irregular` | Bassa |
| Avanti e indietro su una linea girata di oltre 20° dal percorso (sul posto o di traverso), almeno quattro penetrazioni, entro due volte `tie.maxAmplitude` | `backForth`; non è una figura, perché nessuna figura ha tutti i punti su una linea (Signor Poletti, 06/12) | `tie.irregular` | 0,7 |
| **Fermatura larga sulla linea** (M4, passo 8): a un capo di un punto triplo, entro 12 punti, il filo torna indietro di due o più punti di seguito su quelli già cuciti, poi riparte (quadrati 5–7 di 514). In un punto triplo ogni ritorno è di un punto solo. Vale solo se la linea che segue è un punto triplo: almeno metà dei suoi punti ripassa su punti già cuciti (non un satin dopo la sua passata centrale) | `backForth` | `tie.overTheLine` | 0,7 |
| Nessuna fermatura | `ties` senza quell'estremo | — | — |
| Fermatura in mezzo a un tratto | `forceLock: true` sull'oggetto | — | — |

Lo stile più frequente va in `machine.lockStart`/`lockEnd`; l'oggetto ha un `lock` proprio solo dove lo stile è diverso. Nei `manual` le fermature restano dentro i nodi, perché il Designer non aggiunge fermature ai `manual` senza `forceLock` **[D]**.

**Sottopunti del satin** (`SatinParams` **[D]**)

| Nel DST | NSD | Approssimazione dichiarata |
|---|---|---|
| Punto steso lungo l'asse della colonna | `centerWalk: true` | — |
| Punto steso lungo i due bordi | `contourUnderlay: true` | — |
| Zigzag rado tra i bordi rientrati, semplice o doppio | `zigzagUnderlay: true` | — |
| Combinazioni (contorno + zigzag, centrale + zigzag) | Più interruttori accesi; l'ordine è del Designer | — |
| Sottopunto perpendicolare o di altro tipo | Il tipo NSD più vicino per copertura (per lo più `zigzagUnderlay`) | `underlay.nearestKind`, confidenza bassa |
| Nessun sottopunto | `centerWalk`, `contourUnderlay`, `zigzagUnderlay` tutti `false`, `underlayAuto: false` | — |

**Copertura satin**

| Nel DST | NSD | Approssimazione dichiarata |
|---|---|---|
| Distanza tra coppie di penetrazioni consecutive sul binario più lungo, misurata **di traverso ai punti** (23/12, provato sul CLI: lungo il binario il Designer cuce `spacing` diviso il coseno dell'inclinazione; oltre 75° resta lungo il binario, perché quei punti non sono righe della colonna (V della M di 018; a 70° la punta della fronda di 601 era `manual` in DST e satin in PES: nella raccolta le righe vere pendono fino a 71°, i falsi da 78° in su); `satin-obliquo.nsd`) | `spacing` | Densità variabile lungo la colonna → mediana, `satin.variableSpacing`; un satin rado (oltre 0,55 mm) a bordi frastagliati prende la densità media, lunghezza della colonna diviso il numero di righe |
| Traversate spezzate | `maxStitchLength` = lunghezza massima del pezzo; `splitStaggers` se lo sfalsamento si ripete | — |
| Un punto sì e uno no accorciato nelle curve | `shortStitchInset` = accorciamento medio (0–1) | — |
| Binari dalle penetrazioni | Satin tra due binari, `pullComp: 0` | `compensation.inShape` |
| Estremi accorciati | `pushComp: 0` | Inglobato nella forma |
| Traversate spezzate con lunghezze o sfalsamenti che si ripetono in sequenza | `splitLengthPattern`, `splitOffsetPattern` **[D]** (varietà, dal 30/11) | Sequenza irregolare → `splitLengthRange`/`splitOffsetRange` con le misure trovate, `satin.irregularSplit` (M5). In una riga poco più larga di un punto uno lungo entra intero di rado: ogni lunghezza conta quanto era difficile che entrasse (606, strisce larghe 4,9 mm). Con un solo buco per riga non si può dire: resta `variety.generic` |
| Due colonne larghe metà, la prima dall'inizio alla fine e la seconda all'indietro, sovrapposte al centro | `bisatin: true` **[D]** | — (M4+) |
| Festone: punti che tornano sempre allo stesso binario | `method: "eStitch"` **[D]** (anche `sStitch`, `zigzag`) | Confidenza più bassa (M4+) |
| Punti dritti sotto la colonna da un punto interno a un estremo, poi la copertura in due tratti che si incontrano in un punto interno | Satin, con `start`/`end` dell'oggetto in quei punti **[D]** (regola S/E interni, 01/12); i punti dritti sono assorbiti come `link` `travel` | `satin.internalStartEnd` se S o E non coincidono entro 0,5 mm |

**Riempimento** (`FillParams` **[D]**)

| Nel DST | NSD | Approssimazione dichiarata |
|---|---|---|
| Lunghezze dei punti o sfalsamenti tra righe che si ripetono in sequenza | `lengthPattern`, `offsetPattern` **[D]** (varietà, dal 30/11); sequenza irregolare → `lengthRange`/`offsetRange` | `fill.irregularPattern` (M5) |
| Righe parallele | `method: "tatami"`, `angle` in gradi **antiorari come si vedono sullo schermo** (cioè nel sistema con y verso l'alto del DST), ridotto a [0, 180): una riga che sale verso destra è tra 0 e 90 **[D]** (`fill.rs`, campo `-angle` nel piano con y verso il basso). Il programma d'origine mostra gli angoli in senso orario: 45° lì sono 135° NSD (file 501–502), `rowSpacing` (distanza tra una riga e la successiva, misurata di traverso alla riga: media di quelle entro 0,11 mm dalla mediana, perché righe a 0,25 mm cadono a 0,2 e 0,3 sulla griglia del DST; non 1/densità, che conta anche il sottopunto: 012 ha righe a 0,30 mm e 0,20 dalla densità), `maxStitchLength` (mediana dei punti dentro le righe, senza il primo e l'ultimo tagliati dal bordo), `staggers` (ogni quante righe le penetrazioni tornano in linea, §2.9 `params.fillLattice`; M4, passo 1, prova `tatami_from_its_rows`) | — |
| Collegamenti interni tra sezioni | I tragitti dell'originale (almeno 3 mm) tra la prima e l'ultima penetrazione del riempimento: se per metà corrono dentro la sagoma, a più di `params.fillEdge` dal contorno, `underpath: true` e `travelLength` (mediana dei loro punti, se sono almeno 5); se per metà corrono lungo il contorno, `underpath: false`; senza tragitti nessun valore (M4, passo 3, prova `underpath_from_the_travels`). Un tatami cucito a blocchi è già un oggetto solo: le sue sezioni stanno nella stessa regione | `link.travel` |
| Bordo cucito prima del sottopunto | `underlayEdge: true` quando i punti del sottopunto entro `params.fillUnderlayEdge` dal contorno, e che girano con lui (entro 30°), fanno **in un giro solo**, con al massimo due punti fuori di seguito, almeno `params.fillUnderlayEdgeShare` di un contorno; altrimenti `false`, sempre scritto. I tragitti da una riga di sottopunto all'altra corrono anche loro lungo il bordo, ma a pezzi (504: incrociato, nessun bordo). Limite: il Designer, a bordo spento, a volte fa lo stesso un giro intero, e nel DST è identico a un bordo. Un giro lungo il bordo cucito prima delle righe è il bordo anche dove il passo 3 l'aveva preso per un tragitto (505: «bordo») | — |
| Righe rade con un altro angolo | `underlay: true`. Angolo, passo, lunghezza e rientro non si scrivono (23/12); la misura del passo 4 di M4 serviva a questi e non c'è più (prova `fill_underlay_as_digitised`: il tipo di 501–505 come in `verita.json`) | — |
| Due passate incrociate | `underlayCross: true` quando una seconda passata ad angolo retto con la prima ha almeno `params.fillUnderlayCross` delle sue righe (504) | — |
| Nessun sottopunto | `underlay: false`, `underlayEdge: false`, `underlayAuto: false` | — |
| Righe dritte e parallele più rade di una copertura (oltre 0,29 mm, `coverage.minDensity`) | `method: "tatami"` con angolo, passo, lunghezza e `staggers` misurati, e la sagoma degli anelli qui sotto. Almeno l'80% del filo entro `check.directionError` dalla direzione comune. Prima di M5 ogni tatami del Designer da 0,3 mm in su usciva `spiral` o `contour`; nella raccolta non ce n'è, lo hanno mostrato le verità delle varietà. Limite: sagoma convessa. Verità `varieta-tatami-rado` | `fill.plainTatami` |
| Anelli concentrici o spirale | Un punto steso che riempie la sua sagoma girando in tondo è un riempimento (Signor Poletti, 22/12, anche 512): 16 raggi dal centro lo incrociano almeno `params.ringCrossings` volte, con almeno `params.ringRegular` dei passi entro un terzo della mediana, e quasi tutti (3/4) lo incrociano. `circular` se un anello a metà tiene la distanza dal centro (un capo del filo o il centro del suo primo giro) e il contorno no (512, 004 o3, 019 o63), con `center` relativo al riquadro; altrimenti `contour` se tra gli anelli ci sono passi verso il centro (004 o2), `spiral` se il filo è uno solo (020 o13). `rowSpacing` = passo tra gli anelli, `maxStitchLength`, `contourClockwise`, `contourDouble` (i due capi vicini). Sagoma: l'inviluppo convesso, che gli anelli devono riempire (vuoto sotto il 2%), o il suo cerchio. Non sicuro, resta punto steso: un buco o un vuoto di più di tre anelli dentro (020 o14), una sagoma che rientra (019 o61). Prova `ring_fills` | `fill.rings` |
| Appliqué (M4, passo 7) | Un punto steso chiuso lungo almeno `params.appliqueMin` (posizionamento), poi una sosta o un cambio colore, poi entro `params.appliqueReach` oggetti un satin che gira tutto intorno: la linea sta nella sua fascia (metà larghezza + `params.appliqueBand`) per almeno `params.appliqueShare`, e la fascia corre lungo tutta la linea. In mezzo solo un fissaggio nella fascia: punto steso anche a pezzi (`tackdown: run`) o zigzag stretto (`zigzag`, con larghezza e passo); un fissaggio che il satin aveva preso come passaggio sulla linea è `run`. Il satin è l'ultimo che soddisfa la regola. Un solo `applique` (verità, §6): la linea di posizionamento è il bordo (`placementInset` 0), `tackdownInset` e `coverOffset` misurati dalla linea, `coverWidth` e `coverSpacing` dalla copertura, `coverUnderlay` se il satin aveva sottopunto, `stops` sempre vero. Provato su 701 (un programma professionale generico) e su tre appliqué cuciti dal CLI (fissaggio a zigzag, fissaggio a pezzi, cerchio). Prova `m4_7_applique_and_foam` | `applique.found`; `applique.oneStop`; `applique.coverDirection` |
| Schiuma (M4, passo 7) | Un satin fitto (`spacing` al massimo `params.foamSpacing`) con un cappuccio: un satin stretto (al massimo `params.foamCap`), lungo come la colonna è larga (entro il 30%), di traverso su un suo capo aperto (centro entro metà larghezza, entro 20°), dello stesso filo, a tre oggetti al più. Signor Poletti (702): contano i cappucci e la densità. **Condizione necessaria (25/12):** prima del gruppo c'è una sosta o un cambio colore, oppure il gruppo è la prima cosa cucita (702 non ha soste). Un gruppo subito dopo un altro con schiuma vale. Senza, le grazie di lettere piccole a passo 0,30–0,34 erano prese per cappucci. Schiume vere perse nella raccolta: nessuna. Prova `foam_only_after_a_stop`. Il satin e le colonne del suo gruppo hanno `foam` (`caps`, `contourPasses` 1, `densityFactor` `params.foamDensity`) e `spacing` moltiplicato per quel fattore, così la densità cucita resta quella dell'originale; il cappuccio entra nel satin. Limite: nei file del CLI il cappuccio è cucito attaccato alla colonna e non è un oggetto a sé, e la regola non lo vede | `foam.found` |
| Altri riempimenti (motivi, meandri, punti a caso) | Il riempimento più vicino se l'adattamento è sufficiente; altrimenti la scala del §3.4 | `fill.otherMethod` |

**Punto steso** (`RunningParams` **[D]**)

| Nel DST | NSD |
|---|---|
| Lunghezza dei punti | `length` (mediana) |
| Percorso ripetuto avanti e indietro | `repeats` = passate |
| Punto triplo (ogni punto avanti-indietro-avanti) | `beanRepeats: 2` |
| Lunghezze alterne regolari | `lengthPattern` |

**Comandi**

| Nel DST | NSD |
|---|---|
| Rasafilo (≥ 3 salti) | `trimAfter: true` sull'ultimo oggetto del tratto |
| 1–2 salti | `link: "jump"` |
| Collegamento cucito tra due oggetti | `link: "join"` (lo strato `link` diventa il collegamento) |
| Cambio colore | Filo nuovo (§1.3) |

**Correzione di uno stop voluto** (decisione: la fa l'utente). Se il cambio colore tra i blocchi n e n+1 era uno stop:

1. `stopAfter: true` sull'ultimo oggetto del blocco n;
2. gli oggetti del blocco n+1 prendono il filo `t<n>`;
3. `t<n+1>` si toglie da `threads` se non è più usato.

Nel Designer sono tre modifiche normali. Una scorciatoia «Cambio colore → stop» nella lista di sequenza è una richiesta facoltativa (RD6).

### 2.7 Rapporto delle perdite

Ogni oggetto porta, nella sua chiave `io.github.effepol.recognition`:

- `recognized`: cosa si è trovato, per esempio `satin.split`;
- `equivalent`: la traduzione scelta, per esempio `satin+contourUnderlay`;
- `records`: i record d'origine coperti;
- `absorbed`: fermature, sottopunti e collegamenti diventati parametri, ognuno con i suoi record, il campo NSD e la confidenza;
- `approximations`: codice stabile e testo con i valori misurati;
- `alternatives`: altre traduzioni possibili, con il loro `stitch` completo;
- `firstPass` (solo satin, facoltativo; Architetto TIMEMACHINE, 25/12): quale dei due punti dello zigzag avanza, dal primo buco in poi. `"square"`: il primo in squadra e il ritorno obliquo, come cuce il Designer; `"slant"`: il primo obliquo; `"split"`: metà per uno, come gli anelli di 020. Il Designer non lo legge: serve al parametro dopo la 1.0. *Regola* (`sides::first_pass`): di ogni passata si misura l'inclinazione rispetto al piolo scritto più vicino; mediana delle passate che lasciano il binario di `start` e di quelle che tornano. La quota di avanzamento della prima deve stare entro `params.firstPassNear` (0,15) da 0, 1 o ½, e le due devono aprirsi di almeno `params.firstPassOpen` (metà) di quanto chiede il passo delle righe. Altrimenti il campo manca: il file non lo dice con chiarezza. *Numeri:* su 773 satin 179 `square`, 140 `split`, 105 `slant`, 349 senza;
- `deviation`: scarto dei punti rigenerati (M5). La scrive **solo il banco**, in `bench/report.json` e nelle copie dei `.nsd` che produce; il `.nsd` del motore non ce l'ha. Causa: nasce dal ricucito del Designer, che il motore e il WebAssembly non hanno, e A.1 vuole gli stessi byte.

**Garanzie per il Designer (24/12).** Il motore scrive sempre:
- nel documento, `nova.ext["io.github.effepol.recognition"].source` con `format` (`"dst"`, `"pes"` o `"jef"`), `name` e `sha256`;
- in ogni oggetto, la chiave `io.github.effepol.recognition` con `records`: un elenco non vuoto di intervalli [primo, ultimo] di record del file d'origine.

Regola del Designer che ci conta: un oggetto resta fermo in Ottimizza se `stitch.type` è `"manual"` e ha `records` non vuoto. Prova: `every_object_says_its_records`.

**Ogni record in un oggetto solo (25/12, con NOVASTITCH).** Le tre condizioni:

1. in ogni oggetto, i record che non sono in `absorbed` sono copertura;
2. un record sta in `absorbed` al massimo una volta, e solo se è nei `records` dell'oggetto;
3. ogni penetrazione del file sta nei `records` di esattamente un oggetto (salti, tagli e cambi colore esclusi).

Prova `every_penetration_in_one_object`, su tutta la raccolta e sui disegni inventati: 399.486 penetrazioni nella raccolta, nessuna orfana e nessuna doppia.

Il documento porta un riepilogo: record, penetrazioni, oggetti, oggetti e penetrazioni in `manual`, confidenza media.

Le grandezze di fermature e sottopunti non sono conservate: il file ne dice solo il tipo (23/12). Non si ripete oggetto per oggetto: lo dice **una volta** `service.sizeNotKept` tra i `warnings` del documento, con `ties` e `underlays`, cioè quanti oggetti hanno una fermatura e quanti un sottopunto dell'originale. Manca se non ce n'è nessuno.

Codici delle approssimazioni (elenco aperto: ogni codice nuovo si aggiunge qui):
`tie.nearestShape`, `tie.irregular`, `tie.overTheLine` (fermatura larga cucita sulla linea, M4), `underlay.nearestKind`, `satin.variableSpacing`, `satin.overLimits` (passo o larghezza oltre i limiti di un satin: `manual`, §2.5), `threadMismatch` (il filo dei parametri non torna con quello dei record, con le due misure, §2.5), `fill.variableSpacing`, `fill.otherMethod`, `fill.rings` (punto steso che gira in tondo tradotto in `circular`, `contour` o `spiral`, M4), `applique.found` (posizionamento, fissaggio e copertura tradotti in un appliqué, M4), `applique.oneStop` (nell'originale una sola sosta; l'appliqué NSD si ferma due volte), `applique.coverDirection` (la copertura dell'originale pende dalla perpendicolare al bordo: mediana e decimo più inclinato in gradi; l'appliqué NSD cuce dritto e a ventaglio negli angoli, perché `AppliqueParams` non ha direzione né stile degli angoli: 701, mediana 4°, un punto su dieci oltre 30°), `foam.found` (satin fitto con cappucci tradotto in schiuma, M4), `compensation.inShape`, `link.travel`, `sequins.notInNsd`, `satin.irregularSplit`, `satin.internalStartEnd`, `fill.irregularPattern`, `shape.simplified` (scarto oltre metà tolleranza), `lowConfidence` (classe scelta con confidenza sotto `accept` grazie all'adattamento), `m2.manualOnly` (tappa tecnica M2: ogni tratto è un `manual`, nessun riconoscimento). Da M3: `fill.notYet` (riempimento riconosciuto, tradotto da M4: per ora i punti restano in un `manual`), `manual.unrecognized` (nessuna traduzione basta: il testo dice il candidato più vicino con confidenza e adattamento).

Dal 16/12: `link.shownAsOriginal` (passaggio lasciato in vista come nell'originale, con i mm); `fill.plainTatami` (riempimento scritto come il tatami più semplice: contorno, direzione, passo delle file, lunghezza del punto, sfalsamento, tipo di sottopunto; nessuna varietà; se le file dell'originale si scostano in media dall'angolo scritto più di `check.directionError`, il testo lo dice con la misura). Una forma a più colonne dà più oggetti dalla stessa copertura: `records` in `shapes.json` dice quali penetrazioni sono di ognuna.

Dalla bozza 7:

- `service.dropped`: punti di collegamento non tradotti, perché il programma fa i suoi passaggi; `records` dice quanti;
  anche gli **avanzi** (Architetto TIMEMACHINE, 22/12): un pezzo `manual` di una o due penetrazioni con il filo tagliato da entrambi i lati non è un oggetto, perché nel Designer avrebbe le sue fermature. Tagliato vuol dire, prima e dopo, prima di un'altra penetrazione: l'inizio, la fine, un cambio colore o un rasafilo, cioè `read.trimJumps` salti che tornano all'ago entro 0,2 mm (il guizzo). Salti dritti sono un punto lungo spezzato e stendono filo: quel pezzo resta (023–025; 018 [1277] e [1279]; 604 [3476]). L'avanzo va all'oggetto dello stesso tratto cucito prima (o dopo, se è il primo), altrimenti a quello dello stesso filo; `scraps` dà i record. Un tratto fatto solo di pezzi così resta com'è. Prova: `no_scraps_as_objects`;
- `underlay.multiCover`: un sottopunto corre sotto più forme (coperture, o colonne della stessa copertura) ed è acceso in ognuna; `classified.json` porta le altre coperture in `underlay.alsoOf`;
- `variety.generic`: varietà non riconosciuta, nessun parametro di varietà (D9). Per un satin spezzato: le righe si dividono in parti uguali, e l'originale se ne scosta oltre `params.splitBeside`. Un riempimento lo dice già con `fill.plainTatami`;
- `corner.reconstructed`: spigoli ricostruiti oltre l'arrotondamento del programma d'origine (D11), cioè a più di `params.cornerRebuilt` da ogni penetrazione dell'oggetto; `corners` dice quanti, `most` di quanto al massimo, in mm;
- `line.constantWidth`: forma scritta come linea (D10), con lo scarto di larghezza.

`underlay.consistency` non esiste più: il sottopunto si decide colonna per colonna (§2.3).

Nel `manual` il rapporto dice perché nessuna traduzione è bastata.

### 2.8 Soglie aggiunte in M3

Tutte in `config.default.json`. Il classificatore di M3 non c'è più (M3B, 16/12). Con lui sono uscite le soglie che usava solo lui: `classify.minFit`, `classify.maxResplitDepth`, `classify.underlay.*`, `classify.fill.*`, `classify.link.*`, `classify.satin.rowAngleVariation`, `classify.satin.minAspect`, `classify.satin.fragmentAcross`, `shape.fillStripFactor`, `params.angleStep`. Quelle della scala (§3.4) tornano con M4, se servono.

| Soglia | Valore | Uso |
|---|---|---|
| `classify.tie.profileTolerance` | 0,15 mm | Ogni punto di un `halfStitch`/`backForth` entro questa distanza dal percorso |
| `classify.tie.lengthTolerance` | 0,08 mm | Un profilo 0 · ½ · 1 · ½ · 0 è `halfStitch` se è lungo quanto il motore di riferimento lo ricava dal primo punto (0,5–1,5 mm) entro questa tolleranza, altrimenti `backForth`. Serve solo a scegliere lo stile |
| `classify.tie.maxStitches` | 9 | Penetrazioni al massimo in una fermatura cercata per confronto (figura di 7 più il punto d'ancoraggio ripetuto) |
| `classify.satin.minReversal` | 0,8 | Quota di traversate che tornano indietro (oltre 90°) per un satin |
| `classify.satin.regularWindow` | 5 | Satin: un passo lungo il binario esterno è regolare se sta entro due volte la mediana dei passi vicini (questo numero per lato); un ventaglio che gira attorno a un punto apre il binario esterno poco per volta (Signor Poletti, 07/12: fascia della bandiera, `604`) |
| `classify.running.maxTurn` | 45° | Svolta mediana oltre la quale la confidenza del punto steso cala (a 0 al doppio) |
| `classify.running.maxReversal` | 0,1 | Quota di inversioni (oltre `segment.reversalAngle`) oltre la quale la confidenza del punto steso cala (a 0 al doppio) |
| `params.maxStitch` | `above` 12,1, `step` 0,1, `cap` 17,2 | Regola di `machine.maxStitch` (§1.3) |
| `shape.bezierTolerance` | 0,1 mm | Satin: scarto medio delle penetrazioni di un binario dal suo tratto tra due pioli (§2.4) |
| `shape.bezierMaxDeviation` | 0,3 mm | Satin: scarto massimo, nei due versi; le penetrazioni di un binario si spargono di un passo del DST e dei punti corti rimasti |
| `shape.lineAngleTolerance` | 15° | Satin: tra due pioli la direzione dei punti dell'originale resta entro questo angolo da quella che farebbe il motore di riferimento |
| `shape.lineMaxTurn` | 150° | Satin: rotazione massima dei punti tra due pioli |
| `shape.cornerAngle` | 30° | Satin: svolta da cui un binario ha uno spigolo (nodo senza maniglie, piolo che lo tocca) |
| `shape.squareAngle` | 25° | Satin: tra due lati dritti e paralleli i punti inclinati meno di così si mettono in squadra… |
| `shape.leanAngle`, `shape.leanSpread` | 5°, 8° | …salvo quando sono inclinati più del primo valore e in modo uguale lungo tutta la colonna (quattro passate su cinque entro il secondo): allora l'inclinazione è voluta e resta (Signor Poletti, 15/12) |
| `shape.lineSquare` | 8° | Una colonna è una linea (D10) solo se i punti sono in squadra entro questo angolo |
| `shape.joinDistance` | 1,5 mm | Satin: una colonna che torna a meno di questa distanza dal suo primo piolo è un anello (§2.4 punto 9) |

### 2.9 Soglie del metodo «prima le coperture» (M3B)

Valori approvati dal Signor Poletti il 15/12 per cominciare; si tarano in opera sulle tavole. Ogni ritocco entra nella PR di M3B con la sua causa, nella sezione «Regole del Signor Poletti». Le soglie dei test che decidono (§4.9) restano fisse durante la tappa.

| Soglia | Valore | Uso |
|---|---|---|
| `coverage.cell` | 0,1 mm | Passo della griglia (§2.2) |
| `coverage.threadWidth` | 0,4 mm (titolo 40) | Larghezza con cui si dipinge un punto; proporzionale per gli altri titoli |
| `coverage.minDensity` | 3,4 mm/mm² (era 1,2) | Densità minima di una regione, sui soli suoi punti. Sulle tavole le coperture partono da 4,9; i sottopunti radi arrivano a 3,3 |
| `coverage.minWidth` | 1,0 mm | Filo parallelo più stretto è una riga, non una copertura |
| `coverage.minShare` | 0,6 | Quota di un punto dentro la copertura della sua direzione |
| `coverage.minArea`, `coverage.minStitches` | 1,0 mm², 6 | Regione minima |
| `coverage.directionTolerance` | 30° | Due punti entro questo angolo sono filo parallelo |
| `coverage.directionBreak` | 35° | Come `shape.directionBreak`, per le regioni |
| `coverage.sparseStep`, `coverage.sparseRatio` | 1,0 mm, 2 | Zigzag rado, da solo o rispetto alla copertura cucita sopra |
| `coverage.sparseDensity`, `coverage.sparseArea` | 2,0 mm/mm², 10 mm² | Satin rado: densità e area minime (barre delle lettere di 018: da 13 mm²) |
| `coverage.sparseZigzag`, `coverage.sparseStraight` | 0,8, 8° | Satin rado: quota di punti in passate che tornano indietro; punti della stessa passata |
| `coverage.sparseUneven` | 0,12 | Satin rado: scarto mediano tra una passata e la seguente, in quota della passata |
| `coverage.sparseLattice`, `coverage.sparseRegular` | 0,15 mm, 0,35 | Satin rado: penetrazioni in fila, e quota da cui è un riempimento |
| `coverage.sparseUnder` | 0,4 | Regione rada coperta per questa quota da una successiva: sottopunto |
| `coverage.hiddenShare` | 0,9 | Una regione coperta per questa quota da una successiva dello stesso tratto è servizio |
| `coverage.fieldStep` | 1,0 mm | Passo dei campioni di direzione in `regions.json` |
| `cover.splitShare` | 0,5 | Quota di passate con penetrazioni interne da cui una copertura è spezzata (era `cover.satinSpan`) |
| `cover.letterShare` | 0,25 | Quota di satin che decide per tutta la sagoma, o che separa due coperture |
| `cover.rowRatio` | 2 | Passate più lunghe rispetto alla mediana: sopra, non vanno da bordo a bordo |
| `cover.wide` | 8,0 mm | Passate da cui un'area può essere tatami per la sua larghezza disuguale (fronda di 601: un solo esempio; vista con il Signor Poletti il 23/12) |
| `cover.unevenRatio` | 3,5 | Passate lunghe rispetto alle corte, da cui l'area è frastagliata (come sopra) |
| `cover.lattice`, `cover.latticeShare`, `cover.latticeWidth` | 0,15 mm, 0,5, 1,4 | Passate con penetrazioni interne senza disegno (quota in fila sotto 0,5) e larghe uguali (nono decimo entro 1,4 volte il primo), non oltre `cover.maxSatinWidth` (M5: un tatami a punti casuali largo 30 mm usciva satin): satin spezzato, non riempimento (018, massimo 0,34; 501: 0,95; le fronde di 601 sono disuguali e restano riempimenti) |
| `cover.maxSatinWidth` | 15 mm | Oltre questa larghezza righe di direzione costante sono un riempimento anche senza sfalsamento |
| `params.fills` | `"tatami"` | Riempimenti come tatami semplice (`fill.plainTatami`); con `"manual"` restano punto per punto (`fill.notYet`) |
| `params.fillRowSpacing` | 0,2–2,0 mm | Passo delle file che il tatami semplice può avere |
| `params.fillStitchLength` | 1,0–7,0 mm | Lunghezza del punto del tatami semplice |
| `params.linkShown` | 2,0 mm | Filo di un passaggio che può restare fuori dal coperto. Il coperto si conta da 0,4 mm dentro il bordo delle colonne: i due bordi che un passaggio attraversa uscendo e rientrando ne prendono quasi 1 mm ciascuno |
| `params.linkInSight` | `true` | Un passaggio può restare in vista dove l'originale lo lasciava in vista (§2.4) |
| `params.travelObjects` | `false` | Un passaggio che non è un punto dritto solo (sotto ciò che si cuce dopo, o in vista sulla strada dell'originale) diventa un oggetto a punto steso. Spento (Signor Poletti, 22/12: «togliere; più tagli fa niente, è il Designer che li toglie»; l'`.nsd` il più pulito possibile): un `join` è un punto dritto solo e nascosto, oppure parte dalla fine di un satin sulla strada dell'originale (l'angolo da cui esce è scelta dell'editor, che la strada la fa da sé: `comandi`); altrimenti si taglia. Raccolta: 217 oggetti di passaggio in meno, tagli da 436 a 584 (originali 396; 612 da 23 a 41); B.6 satin 90,4%, punto steso 96,0%. Acceso dà i 23 tagli di 612 |
| `params.route` | `"original"` | Capi, unioni e tagli come nell'originale, oppure `"fewerTrims"` (§2.5) |
| `params.ends` | `"needle"` | Capi veri, il buco esatto; oppure `"slant"`, sul binario che dà la pendenza, o `"middle"`, al centro del capo della colonna (§2.5) |
| `params.trimHidden` | `false` | Un taglio dove il passaggio dell'originale era nascosto e non è un `join`. Spento (Signor Poletti, 25/12): decide il Designer. 188 tagli in meno nel `.nsd`; ricuciti 687 invece di 759 |
| `params.firstPassNear`, `params.firstPassOpen` | 0,15; 0,5 | `firstPass` (§2.7): distanza della quota di avanzamento da 0, ½ o 1; apertura minima delle due passate, in quota di quella che chiede il passo |
| `params.varietyNear`, `params.varietyShare` | 0,15 mm; 0,9 | Varietà (§2.5): distanza di una penetrazione dal reticolo; quota di righe e di punti che ci devono stare |
| `params.linkSameRoad` | 0,4 mm | Distanza massima di un passaggio in vista dal filo dell'originale |
| `params.endOutside` | 0,3 mm | Oltre questa distanza dalla forma l'ultimo buco di un satin è del collegamento, e `end` va sull'ultima riga (§2.5) |
| `params.startOutside` | 0,3 mm | Lo stesso per il primo buco e il filo che arriva: `start` va sulla prima riga (§2.5) |
| `params.threadDoubt`, `params.threadManual`, `params.threadSlack` | 1,35; 2; 10 mm | Fiducia dal filo (§2.5): rapporto da cui la fiducia scende, rapporto da cui è `manual`, scarto minimo in lunghezza |
| `classify.satin.maxSpacing` | 1,1 mm (era 1,0) | Passo massimo di un satin, anche alla fine (§2.5) |
| `coverage.zigzagRows`, `coverage.zigzagStep`, `coverage.zigzagMost` | 14; 0,5; 1,1 mm | Satin rado dalle righe (§2.3): righe minime, passo minimo e massimo |
| `coverage.shortWidth`, `coverage.shortMost`, `coverage.shortRows`, `coverage.shortStep`, `coverage.shortUneven` | 0,5 mm; 2,0 mm; 8; 0,2 mm; 0,25 | Colonna piccola (§2.3): larghezza da e a, righe minime, passo minimo, scarto relativo ammesso |
| `cover.levelShare`, `cover.levelSteps` | 0,7; 0,45 | Tatami piccolo (§2.3): quota di punti lunghi in piano, quota di righe con il passo corto dopo |
| `strokes.passDistance`, `strokes.passAngle` | 1,0 mm, 30° | Due giri della stessa linea |
| `strokes.starTurn`, `strokes.starTurns`, `strokes.starWidth` | 100°, 6, 0,75 | Una stella: svolte, quante, raggio in punti medi |
| `strokes.wayLength` | 15 mm | Il filo più lungo tra una stella e l'altra |
| `strokes.ringShare` | 0,40 | Quota delle linee che è l'anello ripassato, perché il percorso si ridisegni |
| `strokes.tieSized` | 1,5 | Un pezzo largo al massimo tante volte le sue fermature è tutto disegno |
| `strokes.touch`, `strokes.touchShare` | 0,25 mm, 0,2 | Due giri sono la stessa linea se per questa quota della strada sono vicini così; altrimenti sono due linee affiancate |
| `strokes.again`, `strokes.mostStrokes`, `strokes.mostPasses` | 0,25; 24; 4,5 | Quota del percorso cucita più di una volta da cui si cercano i giri; oltre quelle linee o quei giri il percorso resta com'è |
| `strokes.meet`, `strokes.straight` | 0,6 mm, 30° | Due tratti sono uno se si incontrano così vicini e proseguono così dritti |
| `strokes.least`, `strokes.short`, `strokes.scrap`, `strokes.change` | 40; 2; 1; 8 mm | Percorso minimo da smontare; tratto più corto che è una linea; ritaglio che si toglie; quanto deve durare un cambio del numero di giri |
| `strokes.wayRound` | 1,5 | Il filo tra due stelle è un passaggio se è lungo al massimo tante volte la retta |
| `teeth.least`, `teeth.share` | 8; 0,9 | Denti (K.5): quanti almeno, e quale quota deve essere regolare |
| `teeth.minWidth`, `teeth.minSpacing` | 1,0 mm, 1,0 mm | Più stretti o più fitti non sono denti |
| `teeth.width`, `teeth.widthShare`, `teeth.uneven` | 0,3 mm; 0,15; 0,35 | Scarto della larghezza e della distanza tra un dente e l'altro |
| `teeth.back`, `teeth.lean` | 0,2 mm; 1,1 | Un dente del festone torna nello stesso foro; quanto può pendere, in larghezze (verso un angolo il Designer li inclina **[D]**) |
| `teeth.tolerance`, `teeth.straight`, `teeth.corner` | 0,1 mm; 0,12 mm; 30° | La linea di mezzo: scarto, lato dritto, angolo |
| `params.cornerRebuilt`, `params.splitBeside` | 0,2 mm, 0,6 mm | Codici `corner.reconstructed` e `variety.generic` (§2.7) |
| `cover.ordered` | 0,35 | Accordo minimo della direzione di 8 punti di seguito in una copertura; sotto è filo senza ordine, `manual` (C.12) |
| `cover.alignedRows` | 0,6 mm | Le passate finiscono accanto a quelle prima: niente sfalsamento, quindi satin |
| `cover.unevenRows` | 100 | Passate che servono per dire che un'area è frastagliata |
| `groups.touch` | 0,3 mm | Gruppi «Dividi e dirigi»: il capo di una colonna a questa distanza da un'altra la incontra; più lontano sono due lettere (E e N di 003) |
| `groups.lapShare` | 0,25 | Due capi nello stesso angolo si sovrappongono (`laps`) se le colonne hanno in comune questa quota del quadrato della più stretta |
| `groups.reach`, `groups.snap` | 0,35 mm, 0,45 mm | Di quanto si allunga un capo per chiudere la fessura con la colonna che incontra; distanza da un nodo della sagoma a cui si aggancia una linea |
| `groups.overlap` | 0,3 mm | Entrata minima ai tagli (Signor Poletti, 16/12); se l'originale entra di più si scrive la misura |
| `groups.hole`, `groups.tolerance` | 0,5 mm², 0,05 mm | Buco minimo della sagoma; scarto delle sue curve |
| `groups.underFirst` | 0,95 | Quota dei punti di sottopunto della lettera cuciti prima delle coperture, da cui l'originale li cuce per primi |
| `cover.borderRows` | 20 | Passate minime per parte nel taglio tra un riempimento e il suo bordo satin cuciti di seguito (013): file spezzate da una parte, passate intere da bordo a bordo, larghe al massimo la metà e tutto attorno al riempimento, dall'altra. Il riempimento prende contorno, direzione e densità dai soli suoi punti |
| `columns.touch`, `columns.onwards`, `columns.onwardsMet` | 1,5 mm, 155°, 140° | Due pezzi sono una colonna (§2.4, «Colonne», punto 2) |
| `columns.parallel`, `columns.oneRow` | 10°, 1,0 mm | Lo stesso, con i punti dei due capi paralleli |
| `columns.small` | 1,5 mm | Sotto questa larghezza due pezzi si uniscono anche se un'altra colonna li attraversa |
| `columns.exit` | 0,6 mm | L'ultimo punto è l'uscita, non una passata, se finisce così fuori dal suo bordo |
| `columns.under` | 0,5 mm | Uno zigzag rado è sotto le righe cucite dopo, se passano così vicine |
| `columns.rowStep`, `columns.rowShare`, `columns.rowTurn`, `columns.rowBack` | 1,6; 0,75; 40°; 0,4 | Un punto dopo l'ultima riga è ancora una riga (§2.4, «Fino all'ultima riga»): avanzamento massimo in passi di riga, larghezza minima rispetto a quella attesa, rotazione massima |
| `outline.reach` | 0,35 mm | Distanza dal bordo dipinto delle penetrazioni che sono sul bordo |
| `outline.corner`, `outline.bend`, `outline.tip` | 60°, 30°, 110° | Spigolo; svolta minima guardata; punta che il programma d'origine arrotonda |
| `outline.tolerance`, `outline.fillTolerance` | 0,2 mm, 0,35 mm | Scarto del contorno dalle penetrazioni, e lo stesso per un riempimento. 0,35 mm: a 0,1 la curva seguirebbe i gradini di fine riga (`rowSpacing` tipico 0,4) (Architetto TIMEMACHINE, 24/12) |
| `outline.side`, `outline.sideInCurve` | 3 mm, 8 mm | Lato dritto minimo da uno spigolo, e in mezzo a una curva |
| `outline.smallRing`, `outline.smallTolerance` | 30 mm, 0,15 mm | Riempimento piccolo disegnato sulle righe (§2.4): perimetro massimo, scarto dal bordo delle righe |
| `shape.fanTurn` | 25° | Rotazione, su una dozzina di passate, da cui è un ventaglio |
| `shape.idleTurn` | 8° | Una linea di direzione che gira i punti meno di così non dice niente e si toglie |
| `shape.minPasses`, `shape.minPassesAlone` | 6, 3 | Passate minime di una colonna; la seconda se la copertura non ne ha una migliore |
| `shape.lostShare`, `shape.lostDistance` | 0,1; 0,6 mm | Oltre questa quota di filo lontano così dalle colonne, la copertura resta `manual` («Niente buchi») |
| `shape.lineLength`, `shape.lineWidth`, `shape.lineWidthShare` | 6; 0,3 mm; 0,15 | Una linea (D10): lunga tante volte la larghezza, larghezza costante entro questi scarti |
| `shape.startOnTheWay` | 1,5 mm | Un inizio a metà colonna è lontano almeno così dai due capi |
| `params.fillEdge` | 0,6 mm | Un tragitto del riempimento così vicino al contorno corre lungo il bordo (`underpath: false`) |
| `params.ringCrossings`, `params.ringRegular` | 8; 0,7 | Riempimenti ad anelli (§2.6): incroci minimi di un raggio dal centro, e quota dei passi regolari |
| `params.appliqueMin`, `params.appliqueReach`, `params.appliqueBand`, `params.appliqueShare` | 20 mm; 12; 0,6 mm; 0,9 | Appliqué (§2.6): lunghezza minima della linea di posizionamento, oggetti entro cui cercare la copertura, margine oltre la fascia, quota dentro la fascia |
| `params.foamCap`, `params.foamSpacing`, `params.foamDensity` | 2,5 mm; 0,35 mm; 1,45 | Schiuma (§2.6): larghezza massima del cappuccio, `spacing` massimo del satin, fattore di densità scritto (quello di NOVAstitch) |
| `params.fillUnderlayEdge`, `params.fillUnderlayEdgeShare`, `params.fillUnderlayCross` | 1,5 mm; 0,7; 0,4 | Sottopunto del riempimento (§2.6): distanza dal contorno di un punto del bordo e quota di un contorno percorsa in un giro solo da cui c'è il bordo (con il bordo da 0,99 in su, senza di solito sotto 0,64); quota di righe ad angolo retto da cui le passate si incrociano |
| `params.fillLattice`, `params.fillRepeat` | 0,15 mm; 0,4 | Tatami dalle righe (M4, passo 1): due penetrazioni di due righe sono in linea entro questa distanza lungo la riga; `staggers` si scrive se almeno questa quota torna in linea, con la ripetizione più corta entro 0,1 dalla migliore (501–505: 4; 601, 604: 3). Sotto, nessun valore (D9) |
| `params.satinSparse`, `params.satinJagged` | 0,55 mm; 0,9 | Un satin rado la cui densità media è sotto questa quota della mediana prende la media (§2.5) |
| `params.linkMargin` | 0,4 mm | Da quanto dentro il bordo di un satin un passaggio è coperto |
| `cover.fillAngleSpread` | 10° | Variazione massima della direzione in un riempimento a direzione costante |
| `shape.directionBreak` | 35° | Salto di direzione che separa due colonne o due coperture dello stesso filo |
| `shape.rungTurn` | 15° | Rotazione della direzione oltre la quale si aggiunge una linea di direzione |
| `shape.simplifyTolerance` | 0,1 mm | Semplificazione della spezzata del punto steso. (Fino a M5 qui era scritto 0,2: la configurazione dice 0,1. Il contorno ha `outline.tolerance`) |
| `shape.sharpAngle` | 60° | Punto steso: da qui una svolta è sempre uno spigolo (M5) |
| `shape.cornerAngle` | 30° | Angolo vivo (come il Designer, MIN_TURN **[D]**); già usato in M3 |
| `service.tieRadius` | 1,5 mm | Distanza della fermatura dall'inizio o dalla fine |
| `service.tieMaxStitches` | 8 | Punti al massimo di una fermatura |
| `service.linkDetour`, `service.linkMaxLength` | 1,5; 15 mm | Un collegamento è lungo al massimo questa volta la distanza diretta, e non oltre |
| `service.bulgeDepth` | 1,0 mm | Una sporgenza di pochi punti è un collegamento solo se resta entro questa distanza dalla copertura. La lunghezza da sola non distingue: 90 casi nella raccolta, tutti sotto 15 mm |
| `service.centerBand` | 0,15 | Sottopunto centrale entro questa quota della larghezza dalla linea di mezzo, o entro un filo |
| `service.contourInset` | 1,6 mm | Distanza massima del contorno dal bordo |
| `service.zigzagAcross` | 0,3 | Quota della larghezza attraversata da un punto dello zigzag di sottopunto |
| `service.kindShare`, `service.centerShare` | 0,6; 0,75 | Quota di passate sotto cui corre un sottopunto acceso; per il centrale la seconda |
| `service.doubtShare` | 0,4 | Da qui alla soglia decide il colore |
| `service.fillDensity` | 0,5 mm/mm² | Filo minimo del sottopunto di un riempimento |
| `check.areaMatch` | 0,90 | Area coperta in comune tra copertura e oggetto rigenerato (§4.9) |
| `check.directionError` | 10° | Errore medio di direzione nelle zone coperte (§4.9) |

**Costanti tecniche rimaste nel codice** (Architetto TIMEMACHINE, 16/12: le tolleranze di calcolo possono restarci, elencate qui). Passi di campionamento: celle da 0,1 mm (`covers`) e 0,25 mm (`order`), campioni ogni 0,25 mm (`strokes`) e 48 per curva (`fit`), 8 per tratto (`sides`), 12 piani di direzione (`regions`). Finestre di punti vicini: 4, 8 e 12 (`regions`), 5 e 8 (`columns`), 6 e 12 (`fit`), 4, 12 e 5 (`covers`; buchi fino a 1 mm e fili di passaggio larghi mezzo millimetro tolti dal contorno di un riempimento separato). Limiti di ricerca: 10 nodi dispari, 4 mm tra un punto e il suo secondo giro, inversione a 150°, curve entro 0,08 mm con spigoli da 30° (`strokes`). Costi relativi nella scelta dei versi: 10 mm per un passaggio in vista, 0,5 per un ordine diverso dall'originale (`order`). Confidenze scritte nel file: 0,9 e 0,65 (`layers`). Guadagno minimo per cambiare lato di partenza: 1° (`sides`). Angolo vivo: 30°; nodi dello stesso vertice: 0,3 mm (`report`). Penetrazioni minime di un satin guardato dopo una fermatura: 6 (`analyze`). Passate di un satin che non sono una fermatura: da 0,65 a 1,35 volte la larghezza della colonna, l'ultimo punto anche più corto; di un punto triplo: da 0,8 a 1,25 volte la mediana della linea (`end_ties`, 23/12). Fermatura larga di un punto triplo: entro 12 punti dal capo (`over_the_line`). Sagoma dei gruppi (`groups`): 16 punti per curva, bordi considerati uguali entro 0,02–0,06 mm, fessure del bordo fino a 0,25 mm, ritagli fino a 2 mm, area diversa dalle colonne al massimo del 3%. M4 (23/12): in `covers`, il passetto lungo il bordo tra due righe opposte di un tatami, fino a 1,0 mm, conta come un ritorno (il Designer finisce così le righe a 0°); in `ties`, un primo punto sotto 0,35 mm non ha una direzione sua e la prende dalla fermatura, se vanno quasi dalla stessa parte. Un andata e ritorno negli stessi buchi (entro 0,05 mm) fino a un buco che la cucitura usa entro sei punti è un `halfStitch`, anche se il primo punto parte da un'altra parte (angolo di un tatami). In `order`, un `join` in vista all'uscita di un satin sta entro 1,0 mm (o mezza larghezza della colonna) dalla strada dell'originale: è dritto, e l'originale poteva girare al coperto (604).

## 3. Moduli

Il workspace Rust è in `engine/`, con un crate per modulo; il banco di prova è in `bench/`. Ogni crate scrive solo nella sua cartella. Il crate `nsd-rec-model` contiene i tipi degli intermedi (serde), la configurazione e la scrittura dei numeri. È il solo crate che tutti usano e lo cambia solo la PR del suo modulo (M1), con revisione dell'Architetto TIMEMACHINE.

| Modulo | Cartella | Passo | Tappa |
|---|---|---|---|
| model | `engine/crates/model` (`nsd-rec-model`) | Tipi, configurazione, numeri, impronta | M1 |
| testkit | `engine/crates/testkit` (`nsd-rec-testkit`, `publish = false`) | Generatore di DST per i test, anche rovinati | M1 |
| read | `engine/crates/read-dst` (`nsd-rec-read-dst`), `read-pes`, `read-jef`; ciò che hanno in comune è in `read-common` | 1 | M1, M6 |
| segment | `engine/crates/segment` | 2 | M2 |
| classify | `engine/crates/classify` | 3 | M2 (solo tratti e fermature) → M3 → M4 |
| shape | `engine/crates/shape` | 4 | M3, M4, M5 (Bézier) |
| params | `engine/crates/params` | 5 | M2 (solo `manual`) → M3 → M4 → M5 |
| write | `engine/crates/write-nsd` | 6 | M2 |
| pipeline | `engine/crates/recognize` (`nsd-recognize`) | Catena intera | M2 |
| cli | `engine/crates/cli` (binario `dst2nsd`) | — | M2 |
| wasm | `engine/crates/wasm` (`nsd-recognize-wasm`) | — | M2 |
| bench | `bench/` | Banco di prova | M5 |

### 3.1 model

- **Fa:**
  - tipi Rust di ogni intermedio, uguali agli schemi, con lettura e scrittura serde; i campi sconosciuti si conservano (`#[serde(flatten)] extra: Map`);
  - `Config`, letta da JSON e unita ai valori predefiniti (quelli di `config.default.json`, inclusi nel binario con `include_str!`);
  - scrittura dei numeri secondo la SPEC: al massimo 6 decimali, niente zeri finali, niente `-0`, niente esponenti;
  - JSON indentato di 2 spazi, UTF-8 senza BOM;
  - funzioni di geometria che usano solo `libm`.
- **Interfaccia:** `Config::from_json(&str) -> Result<Config, ConfigError>`, `Config::default()`, `to_json_bytes<T: Serialize>(&T) -> Vec<u8>`, i tipi `Stitches`, `Segments`, `Classified`, `Shapes`, `Objects`.
- **Non fa:** riconoscimento.

### 3.2 read (passo 1)

- **Ingressi:** byte del file, nome del file, `config.read`.
- **Uscite:** `Stitches` (§1, schema `stitches.schema.json`).
- **Interfaccia:** `pub fn read_dst(bytes: &[u8], name: &str, cfg: &ReadConfig) -> Result<Stitches, ReadError>`. `ReadError` solo per file vuoti o senza nessun record decodificabile; il resto diventa avvisi. Uguali `read_pes` (§1.6) e `read_jef` (§1.7), con la stessa uscita.
- **Configurazione:** `read.trimJumps` = 3 (DST; JEF senza salti a zero; il PES non lo usa).
- **Formato** (`nsd_recognize::Format::of`): dai byte (`#PES` o `#PEC`; `LA:`; inizio dei punti e colori del JEF che tornano), poi dall'estensione del nome, altrimenti DST. È in `source.format`: `dst`, `pes`, `jef`.
- **Confini:** non interpreta i punti; non sceglie il telaio; non scarta nessun record. Scritto da zero (§0.2).
- **Scelte di M1 approvate (04/12):** in `fields` i valori sono tolti di spazi e NUL solo ai due estremi; se un prefisso si ripete vale la prima riga, mentre le righe `TC` vanno tutte in `threads` (solo quelle con colore `#rrggbb`); lo spostamento di un record si applica a ogni comando, anche `sequinMode` ed `end`; il blocco vuoto dopo l'ultimo cambio colore («colore, fine») non si elenca e non dà avviso; `read.trimJumps` deve essere ≥ 1.

### 3.3 regions (passo 2)

- **Ingressi:** `Stitches`, `config.coverage`.
- **Uscite:** `Regions` (`regions.json`).
- **Interfaccia:** `pub fn regions(st: &Stitches, cfg: &CoverageConfig) -> Regions`.
- **Configurazione:** `segment.*` per blocchi e tratti, `coverage.*` per la griglia (§2.2).
- **Confini:** taglia grosso, dipinge e trova le regioni; non classifica. Il crate resta `nsd-rec-segment` (nome nel codice invariato); la funzione `segment` resta per M2 e per il livello `commands` (D12).

### 3.4 classify (passo 3), con la scala che riduce il `manual`

- **Ingressi:** `Stitches`, `Regions`, la configurazione.
- **Uscite:** `Classified`.
- **Interfaccia:** `layers::layers(st: &Stitches, rg: &Regions, cfg: &Config) -> Classified`, dalle coperture di `covers::covers`.
- **Servizio:** le domande del §2.3, nell'ordine; il risultato è un tipo con la copertura a cui appartiene, mai un oggetto.
- **La scala** (decisione 2: il `manual` va ridotto al minimo). Per uno strato si scende un gradino solo se quello prima non basta:
  1. **Classe migliore:** confidenza ≥ `accept` (0,6) e adattamento ≥ `minFit` (0,7).
  2. **Nuova divisione:** la regione si divide dove la direzione salta di più, e si riprova su ogni parte. Al massimo `maxResplitDepth` (3) livelli. Così una zona mista dà più oggetti riconosciuti invece di un solo `manual`.
  3. **Tipo fattibile con confidenza bassa:** se un tipo ha adattamento ≥ `minFit` ma confidenza sotto `accept`, si sceglie lui con l'approssimazione `lowConfidence`. I punti si riproducono, è solo l'intenzione a essere incerta. Le altre ipotesi vanno in `alternatives`, così il Designer potrà proporre «converti in…».
  4. **Mai `manual` per il servizio:** un sottopunto o una fermatura incerti si traducono comunque nel valore NSD più vicino, o in nessuno, con l'approssimazione dichiarata. Stanno sotto la copertura e un errore lì costa poco.
  5. **Collegamenti** (D7, corretta il 16/12 e il 22/12): un collegamento resta un tipo di connessione quando una retta (`join`) lo rifà. **Di base** (`params.travelObjects` spento, Signor Poletti 22/12) non diventa mai un oggetto: si scrive `join` se è un punto dritto solo e nascosto, o se parte dalla fine di un satin sulla strada dell'originale; altrimenti rasafilo, come nel §2.5. **Solo con `params.travelObjects` acceso** un collegamento su una strada nascosta che una retta non fa diventa un oggetto a punto dritto (`recognized: "link"`), scritto solo se il cucito che viene dopo lo copre (`params.linkShown`), altrimenti `join` o rasafilo; nei gruppi «Dividi e dirigi» questi oggetti stanno nei `linkIds`.
  6. **`manual`** solo per ciò che resta dopo i passi 2–5, e **solo per il tratto minimo**: le parti riconosciute vicine restano riconosciute.
- **Misura:** il riepilogo dà le penetrazioni in `manual` sul totale. Indicazione: **≤ 5%** sul complesso dei file di prova (D2, 04/12). È un indicatore del banco, non un limite: un singolo file può superarlo senza che sia un errore del motore. Un aumento rispetto alla versione precedente sugli stessi file si segnala nel rapporto del banco.
- **Confini:** non costruisce forme definitive. Usa ricostruzioni geometriche provvisorie per misurare l'adattamento, con lo stesso codice del modulo shape, che è una dipendenza.

### 3.5 shape (passo 4)

- **Ingressi:** `Stitches`, `Classified`, `config.shape`.
- **Uscite:** `Shapes`.
- **Interfaccia:**
  - `chain::shapes(st: &Stitches, cl: &Classified, cfg: &ShapeConfig, direction_break: f64) -> Shapes`;
  - funzioni pubbliche per oggetto: `running_path`, `satin_rails`, `centre_line` (D10), `corners` (D11), `fill_areas`, `fit_bezier`.
- **Regole:** §2.4.
- **Confini:** non stima parametri di cucitura.

### 3.6 params (passo 5)

- **Ingressi:** `Stitches`, `Classified`, `Shapes`, `config.params`.
- **Uscite:** `Objects` con `machine`.
- **Interfaccia:** `pub fn params(st: &Stitches, cl: &Classified, sh: &Shapes, cfg: &ParamsConfig) -> Objects`.
- **Regole:** §2.5, §2.6, rapporto delle perdite §2.7.
- **Confini:** solo parametri che esistono nello schema dello standard; si controlla con lo schema nel test P.8.

### 3.7 write (passo 6)

- **Ingressi:** `Stitches`, `Objects`, configurazione completa.
- **Uscite:** byte del `.nsd`.
- **Interfaccia:** `pub fn write_nsd(st: &Stitches, obj: &Objects, cfg: &Config) -> Result<Vec<u8>, WriteError>`.
- **Telaio:**
  1. si calcola l'ingombro delle penetrazioni in mm, larghezza L e altezza A;
  2. il lato del telaio è il più piccolo valore di `write.hoopSizes` (50, 100… 500 mm, poi a passi di `hoopStepAfter` = 50) che sia ≥ max(L, A) + 2·`margin` (10 mm);
  3. il disegno va al centro (§1.4).

  Esempi: 92 mm → 112 → **150**; 30 mm → 50 → **50**; 31 mm → 51 → **100**; 120 × 40 mm → 140 → **150**.
- **Altro:** fili, gruppi, `options.origin`, provenienza (§1.3).
- **Validazione** (decisione dell'Architetto TIMEMACHINE per M2): il risultato si valida contro lo schema dello standard e quello dell'estensione
  - **nei test, sempre** (W.6);
  - nella riga di comando **a richiesta**, con `--validate`, dietro la funzione cargo `validate` (`validate_nsd`); un errore è un difetto del motore (codice d'uscita 3), non un avviso, e non si scrive nulla;
  - **mai nel WebAssembly**, per restare sotto 1,5 MB (A.3).

  `write_nsd` quindi non valida da sé.
- **Confini:** non riconosce nulla; non legge file.

### 3.8 pipeline, CLI, WebAssembly

- **pipeline:** `pub fn recognize(bytes: &[u8], name: &str, cfg: &Config) -> Result<Recognition, Error>`. `Recognition` contiene tutti gli intermedi e `nsd: Vec<u8>`. Le funzioni `run_from(step, …)` ripartono da un intermedio scritto altrove, così un passo si sostituisce.
- **CLI `dst2nsd`:**
  - `dst2nsd input.dst|.pes|.jef -o output.nsd [--mode commands|recognized] [--config cfg.json] [--dump cartella] [--stop-after read|regions|classify|shape|params] [--from file.json] [--force]`;
  - `--mode` (D12): `recognized` (valore di base) è il motore completo; `commands` è il livello di M2: fili, telaio, rasafili e salti tradotti, ogni tratto un `manual`, cuce come il DST. Il livello va anche nella configurazione (`mode`) e nell'interfaccia WebAssembly;
  - ogni `.nsd` scritto porta, quando lo standard li ha, `id` (un UUID nuovo) e `source`: `{ "kind": "converted", "format": "dst", "name", "sha256", "tool": { "name": "dst2nsd", "version" }, "level": "commands" | "recognized" }`. L'estensione del motore registra anche `mode`;
  - non sovrascrive l'ingresso; un file d'uscita esistente si sovrascrive solo con `--force`; scrive prima un file temporaneo e poi lo rinomina;
  - codici di uscita: 0 riuscito (anche con avvisi), 1 uso sbagliato, 2 file illeggibile, 3 difetto interno.
- **WebAssembly** (`bytes` è un DST, un PES o un JEF, §3.2):
  - `recognize(bytes: Uint8Array, name: string, config?: string): { nsd: string, warnings: Warning[], summary: Summary }`, con `mode` nella configurazione (D12), più `recognizeWithIntermediates` per il debug;
  - pensato per girare in un Web Worker; nessun thread, nessun accesso alla rete;
  - dimensione proposta ≤ 1,5 MB compresso con gzip (test A.3).

### 3.9 bench (M5)

- **Ingressi:**
  - file di verità `.nsd` fatti nel Designer;
  - il loro DST, esportato con la riga di comando `novastitch convert` di NOVAstitch Designer a **versione fissata**: binario Linux `novastitch` della pre-release pubblica **`cli-v0.5.0`** di `effepol/novastitch-designer` (tag al commit `0d78c03`), scaricato senza token (RD3, 04/12). Lo schema di quella release è quello dello standard al commit `d3b4e77`;
  - i DST reali del Signor Poletti con il file `verita.json` (appendice A).
- **Procedura:**
  1. `dst2nsd` riconosce il DST;
  2. il Designer riesporta il `.nsd` riconosciuto in DST (`options.origin` tiene lo stesso punto d'inizio);
  3. il lettore del motore legge entrambi i DST;
  4. per ogni oggetto si confrontano le penetrazioni dei suoi `records` con quelle rigenerate nella stessa zona: distanza di Chamfer simmetrica, media e massimo;
  5. i tipi si confrontano con la verità, accoppiando gli oggetti per sovrapposizione delle aree (IoU ≥ 0,5).
- **Uscite:** `bench/report.json` e `bench/report.md`; gli scarti vanno in `deviation` del rapporto e delle **copie** dei `.nsd` che il banco produce (`bench/nsd/`), mai nel `.nsd` del motore (§2.7). Non si mettono nel repository: nel CI sono il riepilogo del job e l'artefatto `b2-banco`.
- **Fatto in M5 (24/12), `bench/bench.py`:** punti 1–4. Ogni oggetto si ricuce **da solo**, senza sottopunto e fermature come in B.6, sui buchi dei suoi `records` meno ciò che è diventato un parametro. Media = media delle due medie; massimo = il più grande dei due versi. A parte si contano i buchi a oltre 3 mm dall'altra parte: dell'originale (tragitti e avanzi messi in conto a un oggetto lontano) e del ricucito. Righe giuste ma sfasate di mezzo passo danno comunque uno scarto: per questo si riporta e basta (D6). 
- **Punto 5, `bench/verita.py` (24/12, B.3 e B.4):** due fonti. `verita.json` non ha coordinate, quindi l'accoppiamento per area non si può fare: gli oggetti si dividono fra le voci in ordine di cucitura (uno a uno se sono tanti quante le voci, altrimenti per rasafilo, per pezzi staccati, per tipo che cambia). Le fermature hanno lì i nomi del programma d'origine: si guarda se ci sono, non quali sono. I file di verità del Designer si accoppiano per area (IoU ≥ 0,5) e danno anche il tipo di fermatura; fuori gli alfabeti, che ha la prova M3.7. Un riempimento con il solo bordo non si può dire nell'NSD **[D]** (con `underlay: false` il Designer non cuce neanche il bordo): vale `underlay` con `underlayEdge` (505). Sotto il 90% lo script esce con errore.
- **Confini:** il codice del Designer non entra nel repository, entra solo il suo binario scaricato dal rilascio fissato. Il banco gira in un job CI separato e il suo esito non blocca le PR del motore (blocca la chiusura di M5).

### 3.10 Determinismo e prestazioni

**Determinismo** (stesso ingresso + stessa configurazione → stessi byte, anche tra nativo e WebAssembly):

- niente `HashMap` nelle uscite: si usano `BTreeMap` o `Vec`;
- niente ora, data o numeri casuali;
- funzioni trigonometriche solo da `libm`;
- ordinamenti con ordine totale (`f64::total_cmp`, e a parità di valore l'indice);
- un solo modo di scrivere i numeri (§3.1);
- `serde_json` con la funzione `float_roundtrip` sempre accesa in tutto il workspace, così la lettura dei decimali è identica nel binario, nei test e nel WebAssembly (04/12, M2).

**Prestazioni** (approvate il 25/11), per un disegno di 100.000 punti su un portatile medio:

| Passo | Nativo | WebAssembly |
|---|---|---|
| Lettura | < 0,2 s | — |
| Segmentazione + classificazione | < 1 s | — |
| Intero DST → NSD | < 6 s, nel job del CI | < 12 s, nel job del CI |

Per stare nei tempi ogni passo deve essere O(n log n) e la ricerca dei vicini passa da una griglia spaziale. Il CI misura i tempi su un file sintetico da 100.000 punti e sul DST reale più grande della raccolta. Per la lettura la soglia nel CI è doppia, perché quella macchina può essere più lenta di un portatile. Per la catena intera il limite è di 6 s e vale nel job del CI, per tutti e due i file; in locale il tempo si stampa soltanto (Signor Poletti, 16/12; prima 3 s). Memoria del WebAssembly dopo 019: 172 MB (K.12, misurata nel job `wasm-a1`; il test ne ammette 1024).

## 4. Test di accettazione

Misure in mm, sistema start-y-down per gli intermedi e coordinate del telaio per l'NSD. I file sintetici li genera il crate di test `engine/crates/testkit` (`nsd-rec-testkit`, non pubblicato) a partire da una descrizione testuale dei record; i DST reali stanno nella raccolta (appendice A). Un modulo è finito quando i suoi test passano e, per ciò che tocca il ricamo, il Signor Poletti ha verificato il risultato.

**Tolleranze e D6.** Le tolleranze di forma e di misura (F, P) sono limiti solo sui file di cui si conosce la risposta esatta: i file di verità scritti a mano e convertiti con NOVAstitch Designer, e i file sintetici del `testkit`. Lì un errore oltre la tolleranza è un errore di calcolo. Sui DST reali un test chiede il **tipo** e i **parametri** dichiarati in `verita.json`; gli scarti geometrici si riportano, ma non fanno fallire il test. Per controllare il riconoscimento sui file reali, ogni Operaio prepara le **tavole** (punti d'origine accanto agli oggetti riconosciuti, colorati per tipo) e il Signor Poletti le corregge.

### 4.1 L — Lettura

| ID | Ingresso | Uscita attesa |
|---|---|---|
| L.1 | Record `05 01 03`, `40 00 03`, `0A 0A 0B`, `00 00 83`, `00 00 C3`, `00 00 F3` | Punto dx = +1,3; punto dy = +0,1 (y verso il basso: è −1 nel DST); punto dx = −12,1; salto 0; `color`; `end` |
| L.2 | 1.000 record casuali | Ultima coordinata = somma intera dei delta / 10, esatta; nessuna coordinata con più di un decimale |
| L.3 | Intestazione con `LA:Logo prova`, `ST` sbagliato | `header.label = "Logo prova"`; avviso `header.stCount`; record letti tutti |
| L.4 | Corpo senza intestazione (lunghezza multipla di 3) | Avviso `header.missing`; record letti dal byte 0 |
| L.5 | Ultimo record di 2 byte | Avviso `record.truncated`; gli altri record intatti |
| L.6 | Nessun `end`; poi un file con 9 byte dopo `end` | `end.missing`; poi `end.trailing` (9 byte) e i record dopo la fine ignorati |
| L.7 | punto, 2 salti, punto · punto, 3 salti, punto · punto, 5 salti, punto | Nessun rasafilo · `trims` [[i, i+2]] · un solo rasafilo di 5 salti; con `trimJumps: 4` i 3 salti non sono un rasafilo |
| L.8 | Spostamento di 30 mm scritto come 3 salti (12,1 + 12,1 + 5,8) | Un rasafilo (decisione del 25/11) |
| L.9 | Cambio colore con dx = +5 unità | Posizione +0,5 mm; due blocchi |
| L.10 | Modalità paillettes, 2 lanci, modalità spenta | Comandi `sequinMode`, `sequinEject`, `sequinEject`, `sequinMode`; avviso `sequins.present` |
| L.11 | Intestazione con due righe `TC:#ff0000,Rosso,1747` | `header.threads` con i due colori |
| L.12 | Ogni DST reale della raccolta | Numero di record = (byte − inizio del corpo) / 3 fino alla fine (inizio del corpo = 512, oppure 0 per i file senza intestazione, L.4); `AX`/`AY`, dove presenti, uguali all'ultima posizione; nessun panico |
| L.13 | Primo record `color` | Nessun blocco vuoto; avviso `color.empty` |
| L.14 | Fine seguita da `1A`; da `1A 00 00`; da `1A 1A`; da `1A` più un record | Nessun avviso; nessun avviso; `end.trailing` (2 byte); `end.trailing` (4 byte) |
| L.15 | 53 record con `ST` 53, 52, 50 | Nessun avviso, nessun avviso, `header.stCount` |
| L.16 | 2 record `color` con `CO` 0, 2, 3, 5 | Nessun avviso, nessun avviso, nessun avviso, `header.coCount` |
| L.17 | Disegno che scende di 25,5 mm, intestazione `+Y 255 −Y 0` | `header.extentsSwapped`, non `header.extents` |
| L.18 | `AX:- /..-` | `header.unreadable` con `AX` e il testo; `last` assente; nessun panico |
| L.19 | `spec/recognition/examples/esempio.dst` | `stitches.json` uguale a `examples/stitches.json`, impronta compresa |
| L.20 | Disegno che non torna all'inizio con `AX` = `AY` = 0 | Nessun `header.last` |
| L.21 | `AY` scritto `     0`, `    +0`, `+    0` | Letto come 0 in tutti e tre, nessun `header.unreadable` |
| L.22 | I 4 campioni di embroidery-ksy (appendice A, gruppo 1) | Come L.12; nessun avviso salvo `header.stCount` in `random1-premier.dst` (245 per 248) |

**PES (M6).** File sintetici del `testkit` in `read-pes/tests/lettura.rs`; file veri in `recognize/tests/formati.rs`.

| ID | Ingresso | Uscita attesa |
|---|---|---|
| L.P.1 | Ogni forma di un valore, byte per byte: `3F 40`, `7F`, `80 40`, `8F BF`, `87 FF`, `88 00`, salto, taglio, `FE B0 02`, `FF` | +63 −64, −1, +64, −65, +2047, −2048…; posizioni esatte |
| L.P.2 | 1.000 spostamenti casuali fino a ±2047 | Ultima posizione = somma intera / 10; al massimo un decimale |
| L.P.3 | Punto d'inizio uguale alla distanza dai bordi; uguale al centro della misura | Non è un record; `fields.start` |
| L.P.4 | Punto d'inizio assente, primo record un salto oppure un punto | Letto come record; `pec.startMissing` |
| L.P.5 | Un salto con il bit `0x20`; 5 salti senza; un gruppo con due bit | Un taglio; nessuno; uno |
| L.P.6 | 3 colori, 3 blocchi; più colori che blocchi; primo record un cambio colore | `threads` dalla tavolozza; `header.coCount`; `color.empty` |
| L.P.7 | Fine mancante; ultimo record tagliato in ogni punto | `end.missing`; `record.truncated`, gli altri record intatti |
| L.P.8 | Fine mancante e miniature dopo i punti | Le miniature non si leggono |
| L.P.9 | Versione `0999`; `#PEC0001`; puntatore sbagliato | `header.version`; letto; `pec.offset` |
| L.P.10 | File vuoto, sola firma, nessun record | `ReadError` |
| L.P.11 | Bit `0x40` | `record.invalid`, valore letto |

**JEF (M6).** Come sopra, in `read-jef/tests/lettura.rs`.

| ID | Ingresso | Uscita attesa |
|---|---|---|
| L.J.1 | `7F 81`, `FF 01`, `05 80`, salto, colore, fine | +127 −127, −1 +1, +5 −128 (`80` è un comando solo in x); y invertita |
| L.J.2 | 1.000 spostamenti casuali | Come L.P.2 |
| L.J.3 | Un salto a zero; tre di fila; tre e poi due salti lunghi; due separati da un punto | Un taglio; uno; uno; due |
| L.J.4 | 2, 3 e 5 salti senza zeri; 3 con `trimJumps: 4` | Nessuno; uno; uno; nessuno |
| L.J.5 | Colori 10, 0, 1; più colori che blocchi | 0 tiene il colore di prima; `header.coCount` |
| L.J.6 | Fine mancante; record tagliato in ogni punto; 3 byte dopo la fine | `end.missing`; `record.truncated`; `end.trailing` |
| L.J.7 | Telaio 3; distanze e lunghezza sbagliate | `header.hoop` con la misura; `header.stCount`, `header.extents` |
| L.J.8 | Inizio dei punti sbagliato | `header.missing`, punti trovati dal numero dei colori |
| L.J.9 | JEF, JEF+, ogni DST della raccolta | Riconosciuto; riconosciuto; mai preso per un JEF |
| L.J.10, L.J.11 | Nessun record; comando sconosciuto | `ReadError`; `record.invalid`, letto come salto |

**Tutti e due i formati**, sui file di `engine/tests/formati/`:

| ID | Ingresso | Uscita attesa |
|---|---|---|
| L.F.1 | 9 DST della raccolta convertiti in PES e JEF da pyembroidery e da NOVAstitch (36 file) | Stesse penetrazioni del DST entro 0,1 mm per asse, stessi blocchi, stessi tagli tra il primo e l'ultimo punto; ogni differenza è del convertitore ed è scritta nel test con la sua causa |
| L.F.2 | 14 file di Brother PE-Design, Janome, Wilcom, Premier+, My Editor e un programma non dichiarato (`ew`) | Misura del disegno giusta (± 0,1 mm), fine trovata, solo gli avvisi previsti |
| L.F.3 | La catena intera su tutti | `.nsd` valido, uguale in due esecuzioni; formato nella provenienza |
| L.F.4 | Nome sbagliato o senza estensione | Il formato viene dai byte |

G.5 (10.000 file casuali per formato), A.1 (`attesi_formati.txt`), G.2 (019 riscritto in PES e in JEF, stessi limiti) e X.5 (riga di comando) coprono anche PES e JEF.

### 4.2 S — Segmentazione

| ID | Ingresso | Uscita attesa |
|---|---|---|
| S.1 | 2 cambi colore | 3 blocchi, `thread` 1, 2, 3 |
| S.2 | Tratto · 2 salti · tratto · rasafilo · tratto | 3 tratti, `end` = `jump`, `trim`, `end` |
| S.3 | Mezza fermatura (l = 1,0) + punto steso 2,5 mm + mezza fermatura | 3 strati: `start`, `middle`, `end`; confini esatti |
| S.4 | Sottopunto centrale andata e ritorno + satin 40 × 4 mm + fermatura | 3 strati; confine tra sottopunto e satin entro 1 punto |
| S.5 | Satin 30 × 4 mm seguito da tatami 30 × 30 mm nello stesso tratto | Strati separati, confine entro 2 punti da quello vero |
| S.6 | Punti di lunghezza 0 dopo ogni salto | `zeroLength` contato (penetrazioni nella stessa posizione del record precedente); nessuno strato fatto solo di punti di lunghezza 0, **tranne** un tratto fatto soltanto di un ancoraggio isolato tra due salti: resta un tratto, perché W.9 viene prima (04/12, M2) |
| S.7 | Ogni file di prova | Ogni record `stitch` è in uno e un solo strato (dalla bozza 7: in una e una sola regione o nel servizio) |

Dalla bozza 7 S.3–S.5 si leggono sulle regioni: S.3, la fermatura è servizio e il punto steso una riga visibile; S.4, il sottopunto è servizio della colonna satin, che è una regione sola; S.5, satin e tatami sono due regioni separate dalla direzione.

### 4.2 bis K — Coperture (M3B)

| ID | Ingresso | Uscita attesa |
|---|---|---|
| K.1 | Lo stesso DST, nativo e WebAssembly | Stessa griglia (somma di controllo delle celle) e stessi poligoni, byte per byte |
| K.2 | Satin 40 × 4 mm con sottopunto centrale e contorno | Una regione satin; due parti di servizio, sottopunto centrale e contorno, della stessa copertura; nessun oggetto in più |
| K.3 | Satin del programma d'origine con punti interi e spezzati alternati (602, pancia della R) | Una regione sola, un satin (non pezzi e collegamenti) |
| K.4 | Bordo satin a larghezza costante, chiuso (605) e aperto | Una linea (satin da linea di mezzo, `stitch.width` entro ±0,1 mm dalla vera), chiusa per il bordo (D10) |
| K.5 | Festone e zigzag larghi 3 mm, passo 2 mm, dritti, curvi e chiusi (`linea-festone-*`, `linea-zigzag-*`, cuciti da cli-v0.5.0) | Una linea con metodo `eStitch` e `zigzag`, `width` entro 0,1 mm, `spacing` entro 0,05 mm, chiusa dove lo è |
| K.6 | Lettere M, N, W dei font del Signor Poletti, cucite in più tratti | Colonne della stessa lettera unite nella stessa sagoma (M3B: giunzioni e gruppo «Dividi e dirigi») |
| K.7 | Angoli di 60°, 90° e 120° in un satin largo 4 mm (`satin-angolo-*`). Gli stili (a 45°, a cappuccio, sovrapposti): gli stessi angoli in due bracci (`satin-angolo-*-mitred`, `-capped`, `-overlap`), cuciti da cli-v0.7.0-ottimizza.2; e la L di 702 | I due vertici sul punto d'incontro dei lati dritti, entro 0,2 mm; `cornerStyle` scritto. Due bracci: un gruppo, con la sua linea e lo stile giusto (D11) |
| K.8 | Punta della A e della V degli alfabeti del programma d'origine (611–614) | Gli spigoli della punta stanno sui fianchi prolungati, entro 0,2 mm, e non sull'ultimo punto (D11) |
| K.9 | Sottopunto sotto due coperture (602, R) | Ogni copertura ha l'interruttore; `underlay.multiCover` |
| K.10 | DST sintetico: due colonne unite per la via corta, poi una linea cucita sopra il loro bordo | Il collegamento sparisce (`service.dropped`), il dettaglio è un punto steso |
| K.11 | `--mode commands` e `--mode recognized` sullo stesso DST | `source.level` giusto; con `commands` ogni tratto un `manual` e W.9 vero (D12) |
| K.12 | 019 (oltre 100.000 punti) | G.2: sotto 6 s nel CI; memoria del WebAssembly riportata |

### 4.3 C — Classificazione

| ID | Ingresso | Uscita attesa |
|---|---|---|
| C.1 | Punto steso dritto 50 mm, punti 2,5 mm | `running`, confidenza ≥ 0,9 |
| C.2 | Mezza fermatura con l = 1,0; avanti-indietro con a = 0,7 | `tie` `halfStitch` (≥ 0,8); `tie` `backForth`; solo lo stile (23/12) |
| C.3 | Ognuna delle 7 figure di fermatura, al 100% e al 150%, girata di 30° | Lo stile giusto a tutte e due le grandezze; la scala non si scrive (23/12). Una colonna satin chiusa da mezza passata non ha fermatura (prova `c3_bis_half_a_pass_is_no_tie`); nella raccolta nessuna grandezza di fermatura (prova `ties_say_only_their_style`) |
| C.4 | Satin 40 × 4 mm, `spacing` 0,4 | `satin` ≥ 0,9 |
| C.5 | Sottopunto centrale seguito dal suo satin; lo stesso punto steso senza satin dopo | `underlay` `centerWalk` con `of` = il satin; `running` |
| C.6 | Zigzag con passo 3,0, rientrato di 0,6, sotto un satin; lo stesso zigzag senza satin | `underlay` `zigzag`; `satin` (rado) |
| C.7 | Satin spezzato largo 12 mm (`maxStitchLength` 7) lungo una curva; tatami 12 × 40 mm a 0° | `satin` con `split: true`; `fill` |
| C.8 | Tatami 30 × 30 mm a 45°, righe a 0,25 | `fill` `tatami` |
| C.9 | Tatami con sottopunto a 90°; con bordo; con due passate incrociate | `underlay` `fillRows` ×1; `edgeRun` + `fillRows`; `fillRows` ×2 |
| C.10 | Punto triplo | `running`, `beanRepeats` 2 |
| C.11 | Collegamento interno tra due sezioni di un tatami | `link` `travel` |
| C.12 (M4) | Tratto di punti sparsi a caso (100 punti entro 10 × 10 mm). In M3B usciva come tre satin | Dopo la scala: `manual` solo per quei punti; gli oggetti vicini restano riconosciuti. Una copertura i cui punti, 8 alla volta, non hanno una direzione comune (mediana della lunghezza della direzione media assiale sotto `cover.ordered`: punti a caso circa 0,3, satin e riempimenti veri da 0,44 in su) è filo senza ordine: `manual`. Prova `c12_scattered_points`; sulla raccolta nessun oggetto cambia (M4, passo 6) |
| C.13 | Tratto misto (satin + 20 punti irregolari + satin) | Due satin riconosciuti più un `manual` di ≤ 25 punti (nuova segmentazione, §3.4 punto 2) |
| C.14 | Fascia diagonale in alto a destra di `604-bandiera` (satin spezzato che finisce a ventaglio) | I record 6500–7200, ventaglio compreso, in un satin; il contorno e il centrale della colonna dopo restano sottopunti |
| C.15 | Pancia della R di `602-lettere-grs` (punti interi e spezzati alternati dove la colonna gira) | I record 480–540 nel satin, non `link` |
| C.16 | Un collegamento per la via corta tra due colonne e un punto steso che segue il bordo di una copertura, cucito sopra (file di verità del Designer e 602) | Il collegamento non è un oggetto (`service.dropped`); il punto steso sopra il bordo è un oggetto `running` (§2.3, Signor Poletti 13/12) |

### 4.4 F — Forma

| ID | Ingresso | Uscita attesa |
|---|---|---|
| F.1 | Quadrato di 20 mm a punto steso | 4 nodi, ognuno entro 0,1 mm dall'angolo vero, `closed: true` |
| F.2 | Satin con binari y = 0 e y = 4, lungo 40 | Binari entro 0,1 mm; stesso numero di nodi sui due binari |
| F.3 | Tatami quadrato 30 × 30 | Contorno entro 0,25 mm dal quadrato vero; area entro il 2% |
| F.4 | Tatami ad anello, esterno Ø 30 e interno Ø 10 | Un'area con un buco; i diametri entro 0,3 mm |
| F.5 | (M5) Cerchio Ø 20 a punto steso | ≤ 8 nodi Bézier; scarto massimo ≤ 0,1 mm |
| F.6 | L in satin disegnata con 5 linee (taglio, squadra all'angolo interno, diagonale, squadra, taglio) | Le stesse 5 linee: angoli entro 3°, lunghezze entro 0,3 mm; binari dritti senza maniglie |
| F.7 | C in satin disegnata con 3 linee e binari a curva | 3 linee; binari con maniglie; scarto medio ≤ 0,1 mm, massimo ≤ 0,3 mm |
| F.8 | L del programma d'origine con punti corti nell'angolo interno (`507-lettera-l-satin`) | 5 linee; quella all'angolo interno e quella del piede in squadra con i binari entro 2° |
| F.11 | Anello satin Ø 30 / Ø 24 di Designer (`satin-anello`, binari chiusi) | Un satin con i due binari chiusi; nessuna coppia di linee (giunzione compresa) a meno di `shape.joinDistance`; curve entro le tolleranze di §2.4 |
| F.12 | Bordo satin dello scudetto `605-scudetto-babbini` | Almeno un satin con i due binari chiusi |

### 4.5 P — Parametri

| ID | Ingresso (fatto nel Designer, poi esportato) | Uscita attesa |
|---|---|---|
| P.1 | Punto steso `length` 2,5 | `length` 2,5 ± 0,05 |
| P.2 | Satin `spacing` 0,4 | `spacing` 0,4 ± 0,02 (non in `satin-angolo-*`: attorno all'angolo di una linea di mezzo il Designer cuce il bordo esterno più rado del passo chiesto, e il motore scrive quello cucito) |
| P.3 | Tatami `rowSpacing` 0,25, `maxStitchLength` 3,0, `angle` 45, `staggers` 4 (`tatami.nsd`; lo stesso con buco, sottopunti e altri angoli: `tatami-*`, `riempimento-*`) | 0,25 ± 0,01; 3,0 ± 0,1; 45 ± 1; 4 (prova `m3_1_round_trip`) |
| P.4 | Satin con contorno e zigzag; satin con centrale; tatami con sottopunto a 90° | Gli interruttori giusti, tutti scritti; nessuna misura del sottopunto (23/12) |
| P.5 | Tatami senza sottopunto | `underlay: false`, `underlayEdge: false`, `underlayAuto: false` scritti |
| P.6 | 10 oggetti con `halfStitch`, 2 con `triangle` | `machine.lockStart = halfStitch`; `lock` proprio solo sui 2 |
| P.7 | Tre oggetti: rasafilo, 2 salti, unione cucita | `trimAfter: true`; `link: "jump"`; `link: "join"` |
| P.8 | Ogni `objects.json` dei test | Ogni `stitch` valida contro lo schema dello standard |
| P.9 | Un satin e un tatami riconosciuti; un `manual` | Compensazione 0 e i suoi parametri in `nova.edited` sui primi due; nessun `nova.edited` sul `manual` |

### 4.6 W — Scrittura

| ID | Ingresso | Uscita attesa |
|---|---|---|
| W.1 | Ingombri 92 × 60, 30 × 30, 31 × 10, 120 × 40 | Telai 150, 50, 100, 150; disegno al centro entro 0,05 mm |
| W.2 | Ogni file di prova | Applicando `transform` a ogni record si ottengono esattamente le coordinate NSD dei nodi `manual` corrispondenti |
| W.3 | DST → NSD → DST con il Designer | Il punto d'inizio del secondo DST è lo stesso del primo (`options.origin`); `esempio` torna uguale, con le lunghezze della fermatura e del sottopunto d'origine date al CLI dalla prova (23/12: il file non le dice) |
| W.4 | 3 blocchi senza `TC`; poi con `TC` | `t1–t3`, «Colore 1–3», colori della tavolozza; poi i colori del `TC` |
| W.5 | Tratto con 3 colonne satin; tratto con un solo oggetto | Stesso `group` e `groupNames` = «Colore 1 · tratto 2»; nessun gruppo |
| W.6 | Ogni uscita | Valida contro lo schema dello standard (da M0) e `recognition.schema.json` |
| W.7 | Ogni uscita | Nessun numero con più di 6 decimali, nessun `-0`; indentazione di 2 spazi; UTF-8 senza BOM |
| W.8 | Ogni uscita | Nessuna chiave semplice fuori dallo schema dello standard; dati propri solo sotto `io.github.effepol.recognition` |
| W.9 | Ogni file di prova | Ogni record `stitch` è nei `records` di un oggetto: **nessuna parte del ricamo manca** |
| W.11 | Ogni uscita | `fabric: "cotton"`, `options.threadWeight: 40`, ogni filo con `weight: 40` |
| W.10 | Uscita di M2 (tutto `manual`) | Si apre nel Designer come qualunque `.nsd` (verifica del Signor Poletti) |

### 4.7 G — Generali

| ID | Ingresso | Uscita attesa |
|---|---|---|
| G.1 | Ogni file di prova, due esecuzioni; nativo e WebAssembly | Byte identici |
| G.2 | File sintetico da 100.000 punti; DST reale più grande | Tempi del §3.10; per la catena intera sotto 6 s tutti e due, misurati nel job del CI (in locale solo indicativo; Signor Poletti, 16/12) |
| G.3 | Ogni intermedio prodotto dai test | Valida contro il suo schema |
| G.4 | Configurazione con una soglia cambiata | Il risultato cambia come previsto (L.7); la configurazione usata è nella provenienza |
| G.5 | 10.000 file casuali (proptest) e i file danneggiati della raccolta | Nessun panico: errore o avvisi |
| G.6 | `cargo deny check licenses` | Solo licenze ammesse (§0.2) |
| G.7 | Intermedi con `source.sha256` diversi | Errore `source.mismatch` |

### 4.8 X e A — Riga di comando e WebAssembly

| ID | Ingresso | Uscita attesa |
|---|---|---|
| X.1 | `dst2nsd a.dst -o a.nsd` | Codice 0; `a.nsd` scritto |
| X.2 | `--dump out/` | I cinque intermedi in `out/`, validi |
| X.3 | `--from out/classified.json` | Stessi byte dell'esecuzione intera |
| X.4 | File illeggibile; `-o` uguale all'ingresso; uscita esistente senza `--force` | Codice 2; codice 1; codice 1, niente scritto |
| A.1 | Stessi file della CLI | Stesso `.nsd` byte per byte |
| A.2 | 100.000 punti (019) in Chromium senza interfaccia, in un Web Worker: `engine/crates/wasm/web/chromium.mjs`, la più lenta di tre volte | < 12 s (Signor Poletti, 16/12); stesso `.nsd` del nativo |
| A.3 | Pacchetto WebAssembly: modulo e colla JavaScript | ≤ 1,5 MB compresso con gzip |

### 4.9 B — Banco di prova e soglie di successo

Le soglie sono quelle approvate il 25/11 «per cominciare», riviste il 06/12 con D6 e il 15/12 con D8: decidono il tipo, i parametri, l'area e la direzione (B.1, B.3, B.4, B.6, B.7); lo scarto dei punti (B.2), il `manual` (B.5), le varietà e il numero di linee di direzione si riportano. Si rivedono ancora a M4.

**A che cosa servono (24/12, principio del §0.1).** Il banco trova gli errori di riconoscimento; non è un obiettivo. Una scelta che alza un numero e rende il `.nsd` meno vero non si fa. Un numero che scende con un `.nsd` più vero si accetta, con la causa scritta; se la causa è il Designer, si segnala a NOVASTITCH.

**Misure del `.nsd`**, a ogni passo, accanto al banco (`bench/misure_nsd.py`, job `w3-novastitch`; si riportano, nessuna soglia): nodi per oggetto (mediana e massimo per tipo), oggetti per file, quota `manual` (B.5), B.3 e B.4. Prima misura (24/12): satin 8 nodi e al massimo 130, punto steso 6 e 787, riempimento 5 e 44; 8 oggetti per file di mediana e al massimo 94; `manual` 0,05%.

| ID | Misura | Soglia |
|---|---|---|
| B.1 | Parti del ricamo mancanti nel file (anche come `manual`) | 0 (W.9) |
| B.2 | Scarto medio dei punti rigenerati sugli oggetti riconosciuti | < 0,3 mm, **indicazione e non limite** (D6): il banco lo riporta per file, non fallisce. Prima misura (M5, 24/12): 0,32 mm su 1054 oggetti (satin 0,26, punto steso 0,34, riempimenti 0,40); 38 file su 54 sotto 0,3 |
| B.6 | Area coperta in comune tra copertura originale e oggetto rigenerato (D8). Si dipinge il filo e si chiudono i buchi tra le righe fino a 1 mm. **Oggetti radi** (Architetto TIMEMACHINE, 22/12): per un riempimento o un satin le cui righe nell'**originale** distano più di 1 mm (dal mezzo di ogni punto, di traverso, al filo più vicino che non sia il punto prima o dopo; mediana) la chiusura vale quel passo, al massimo 3 mm, uguale sui due lati. Il passo è quello dell'originale, non del `.nsd`, perché un passo sbagliato largo non passi meglio. Causa: anelli e righe a 2–3 mm rifatti con un'altra fase hanno poco filo in comune anche quando tipo e passo sono giusti (004 o2 e o3, 020/022 o13: 23–30% grezzi). Il rapporto dà per gli oggetti radi l'area grezza e la chiusa; la soglia vale sulla chiusa | ≥ 90% (`check.areaMatch`) per oggetto; un oggetto dentro B.6 e B.7 è «buono», e per chiudere M3B deve esserlo almeno il 90% di ogni tipo (Architetto TIMEMACHINE, 16/12). La prova è `b6_b7_novastitch` (job `w3-novastitch`, con cli-v0.7.1-prova-strumenti.4.1 dal 24/12: `start` ed `end` esatti; prima cli-v0.7.0-ottimizza.2): elenca ogni oggetto fuori soglia con la sua misura e conta a parte i passaggi («link»), file per file, e accanto alla quota di oggetti buoni riporta quella pesata per area coperta, che non decide. **Appliqué** (Architetto TIMEMACHINE, 22/12): conta solo l'area; la direzione si riporta e non decide, finché `AppliqueParams` non ha direzione e stile degli angoli della copertura. Causa: in 701 la copertura del programma d'origine parte inclinata e si raddrizza a metà lato, e negli angoli fa una giunzione a 45°; il Designer cuce la copertura dritta e a ventaglio negli angoli (701: area 100%, direzione 11°; lato alto 23°, gli altri 4–7°) |
| B.7 | Errore medio di direzione nelle zone coperte (D8), su quadretti di 1 mm. **Satin radi** (24/12): gli 11° dell'anello di 020 e 022 non vengono dal quadretto (a 2, 3 e 4 mm restano 11,0°, 11,2° e 10,8°). L'originale divide l'avanzamento tra le due gambe dello zigzag (−12,6° e +12,1° dal raggio), il Designer cuce una gamba in squadra e l'altra tutta inclinata (−1,1° e +22,6°): la direzione media gira davvero. **Satin, dal 25/12:** con `start` sul buco vero (§0.1) gli oggetti buoni erano 86,8%; corrette le nostre righe ai capi (passo 6) sono 89,5% (B.6 da sola 94,7%): il resto è il Designer, che comincia sempre in squadra. Il minimo del banco per i satin è 85%, per gli altri tipi resta 90% | ≤ 10° (`check.directionError`) |
| B.8 | **Il disegno intero** ricucito contro l'originale (Architetto TIMEMACHINE, 24/12), per file: area in comune (filo 0,4 mm, buchi chiusi fino a 1 mm), direzione del filo che resta sopra, tagli, mm di filo in vista in più e in meno (a oltre 0,9 mm da ogni filo dell'altro), penetrazioni dell'originale a oltre 0,45 mm dal filo ricucito (misura di NOVASTITCH, 25/12: vede la riga persa a un capo), punti. Causa: B.6 e B.7 guardano un oggetto alla volta e non vedevano l'ordine e i collegamenti di 604 e 601. Limiti: un filo sopra il proprio ricamo non conta come «in più»; gli anelli radi sfasati contano da tutte e due le parti | Solo riportata, senza soglia: la decidono Architetto e Signor Poletti dopo qualche giro. `tools/misure/vista.py` nel job `w3-novastitch`; tabella nel riepilogo del job, immagini originale / ricucito / differenze come artefatto `b8-immagini` |
| B.3 | Tipo giusto su quadrati, cerchi, lettere in satin, riempimenti semplici | ≥ 90% |
| B.4 | Sottopunto e fermature del tipo giusto sugli oggetti riconosciuti | ≥ 90% |
| B.5 | Penetrazioni in `manual`, sul complesso della raccolta | ≤ 5%, indicazione e non limite (D2): il banco la riporta, non fallisce |

## 5. Ordine di lavoro e rilasci

| Tappa | Contenuto | Test | Chi verifica |
|---|---|---|---|
| **M0** | Repository: README, SPEC, GOVERNANCE, licenze (`LICENSE` MIT per codice, schema ed esempi; `LICENSE-SPEC` CC BY 4.0 per i testi), `schema/` con nomi neutri (RD1), `examples/`; CI (fmt, clippy, test, schemi, `cargo deny`, build WebAssembly); protezione di `main` (niente unioni con il CI rosso) | G.3, G.6, esempi validi | Architetto TIMEMACHINE |
| **M1** | model + read; `stitches.json` sui DST reali | L.1–L.13, G.1 (lettura), G.5 (lettura) | Architetto TIMEMACHINE; il Signor Poletti fornisce i file |
| **M2** | segment, write, pipeline, CLI, WebAssembly; un `manual` per tratto, con rasafili e salti già tradotti in `trimAfter`/`link` e fili e telaio corretti. **Tappa tecnica** | S.1–S.3, S.6, S.7, W.1–W.10, X, A.1, G.1–G.4 | Signor Poletti: W.10 nel Designer |
| **M3** | Fermature, punto steso, satin (con sottopunti del satin, che sono già nella tabella). **Pioniere** (PR #16): ha provato il riconoscimento dalla sequenza dei punti; i suoi esiti e il documento di stato del 07/12 hanno portato a D7–D12. Non si chiude: la sostituisce M3B | C.1–C.6, C.10, F.1, F.2, P.1, P.2, P.6, P.7 | — |
| **M3B** | **Tatami semplice** (Architetto TIMEMACHINE, 16/12): contorno, direzione, passo, lunghezza, sottopunto sì o no. **B.6 e B.7 obbligatori** per chiudere. Il metodo «prima le coperture» (D7–D12) sul codice di M3: dipingere e regioni (§2.2), coperture e servizio (§2.3), forma di satin e punto steso con linee (D10) e angoli (D11), varietà (D9), livelli `commands` / `recognized` e `id` / `source` (D12). I gruppi «Dividi e dirigi» per le lettere, anticipati da M4 (decisione del Signor Poletti, 15/12): le colonne di satin di una stessa lettera (stesso filo, unite senza taglio, bordi che si toccano) in un gruppo `nova.splitGroups` (`SplitGroup` di `nsd.schema.json`: `source` = la sagoma con i buchi, `cuts`, `rungs`, `start`, `end`, `stitch`, `pieceIds`, `linkIds`, `overlap` misurato tra le colonne e sempre scritto, `laps` per gli angoli che si sovrappongono senza taglio, `underlay` `"first"` quando l'originale cuce prima tutti i sottopunti del gruppo, `"perPart"` altrimenti). Le colonne restano oggetti satin con il `group` del gruppo, i collegamenti oggetti a punto dritto. `cornerStyle` si scrive sempre (§2.5), `contourUnderlayIds` solo se il gruppo ha il suo contorno come oggetto (§2.4: oggi mai). La parte degli stili di K.7 aspetta il nuovo CLI. File a `schemaVersion` 1 (RD8, decisione del Signor Poletti del 06/12). Il riempimento si riconosce come tipo; la sua traduzione resta M4. Tavole a ogni passo | K.1–K.12, S.3–S.7 (sulle regioni), C.1–C.6, C.10, C.14–C.16, F.1, F.2, P.1, P.2, P.6, P.7, B.6, B.7, M3.7 (alfabeti, anche 5.16–5.19) | Signor Poletti: tavole e prova a macchina su 3 file |
| **M4** | **Tatami completo:** sezioni, più direzioni, sottopunto con parametri, contorno e spirale. Tatami e sottopunti del riempimento (parametri, sezioni, buchi, dal metodo di M3B), la scala completa del §3.4, appliqué e schiuma. **Primo rilascio utile** | Tutti i C (C.12: oggi esce come punto steso), S.4, S.5, F.3, F.4, P.3–P.5, P.8, B.1, B.5 sui file reali | Signor Poletti; revisione delle soglie |
| **M5** | Bézier per il riempimento, stima fine dei parametri e delle varietà, banco di prova col Designer con area e direzione (B.6, B.7), `deviation` | F.5, B.2–B.7, A.2, A.3, G.2 completo | Signor Poletti + banco |
| **M6** | Altri lettori: **PES e JEF** (§1.6, §1.7), con la stessa uscita `stitches.json`. EXP è fuori (Signor Poletti, 22/12); altri formati solo se li chiede lui | L.P.*, L.J.*, L.F.*, A.1, G.2, G.5, X.5 | Architetto TIMEMACHINE; il Signor Poletti apre nel Designer un PES e un JEF riconosciuti |

Gli Operai TIMEMACHINE ricevono un brief per tappa (A5), dopo l'approvazione di questo contratto. Ogni PR fa girare i test del suo modulo; nessuna PR si unisce con il CI rosso.

## 6. Rischi

| Rischio | Causa | Contromisura |
|---|---|---|
| Fermature scambiate per dettagli e viceversa | Fermature e piccoli dettagli sono entrambi pochi punti corti | Fermature solo agli estremi, con ritorno al punto d'ancoraggio (§2.3); test C.2, C.3 sui DST reali di programmi diversi |
| Ogni programma ha convenzioni sue | Rasafili, fermature e sottopunti cambiano da un programma all’altro | Raccolta di prova con l'origine di ogni file (appendice A); soglie in configurazione |
| Compensazione contata due volte | La forma ricostruita contiene già la compensazione; un preset del Designer ne aggiunge altra | D1 → a: compensazione 0 e parametri in `nova.edited` (§2.5, RD5); approssimazione `compensation.inShape` dichiarata; test P.9 |
| Parametri di arrivo sbagliati | Valori letti dal codice del Designer **[D]**, che può cambiare | RD2: conferma del Designer; banco a versione fissata; test P.8 sullo schema |
| Schema dello standard non ancora nel repository | Oggi sta nel Designer con nomi NOVAstitch | RD1 prima di M0; fino ad allora il CI usa una copia dello schema CC0 del Designer, al commit indicato |
| Determinismo rotto tra nativo e WebAssembly | Funzioni matematiche o ordinamenti diversi | `libm`, ordine totale, test G.1 su ogni PR |
| Tempi fuori soglia | Ricerche dei vicini quadratiche su 100.000 punti | Griglia spaziale; test G.2 su ogni PR che tocca segment, classify o shape |
| Troppi `manual` | Ricami fuori dagli schemi (punti a caso, motivi) | La scala del §3.4; indicatore B.5 per ogni tappa |
| 019, visto da B.8 (24/12) | **o47: chiuso in M5.** Il Designer non chiudeva la linea: il motore la faceva partire dal capo lontano, e il tratto in vista era il `join` di 40 mm fin lì. Due errori in `order.rs`: una strada nascosta ma non dritta escludeva quella dell'originale; si controllava che fosse dritto il filo dell'originale e non il `join` scritto. **o63:** l'inviluppo convesso va bene; sbagliava la curva, controllata solo sui vertici, che in mezzo sporgeva di 5,1 mm | Prova `there_and_back_from_the_near_end`; curva: chiusa, prova `outline_between_its_points_019` |
| Satin di B.6/B.7 al minimo | Il satin era a 682 buoni su 757, il minimo esatto del 90%, con cli-v0.5.0 e cli-v0.7.0-ottimizza.2; senza oggetti di passaggio (c737d3f) è a 684 su cli-v0.7.0: due oggetti di margine (Architetto TIMEMACHINE, 22/12) | In M4 ogni regola nuova si misura subito su B.6/B.7, con l'elenco degli oggetti fuori soglia |
| Ricami dei clienti in un repository pubblico | La raccolta di prova è pubblica | D4: il Signor Poletti fornisce solo file pubblicabili; `info.json` di ogni file dichiara autore e licenza, e un test rifiuta un file senza licenza |
| Rapporto delle perdite troppo grande | Molti oggetti con molte note | Codici brevi; `alternatives` solo sotto `accept`; misura della dimensione nei test |
| Binario del banco non scaricabile dal CI | Le build tecniche di NOVAstitch Designer sono bozze di release, che non si scaricano senza credenziali; un repository privato avrebbe lo stesso problema | Pre-release pubblica a parte, con tag `cli-v…` e il solo binario Linux (deciso il 04/12, RD3); se un giorno servisse, token di sola lettura nei segreti; il banco è un job separato e non blocca le PR (§3.9) |
| NOVAstitch Designer cambia i parametri dopo il commit di riferimento | Il modello cresce di continuo (dal 25/11 al 04/12: varietà, bisatin, S/E interni) | Un solo commit di riferimento (`b8c786a`), aggiornato con una PR al contratto; test P.8 contro lo schema di quel commit |
| Rischio legale sulla lettura del Designer | Il codice GPL è stato letto (decisione 5 → c) | Dal Designer si sono presi solo fatti (nomi dei campi, unità, valori predefiniti, convenzioni), citati con **[D]**; il lettore DST si scrive da zero partendo dalle fonti pubbliche e da pyembroidery (MIT) |

**Difetti rimandati** alla prima revisione dopo la 0.4.0, o più in là (Signor Poletti, 23/12):
- 018: la V in mezzo ad alcune M aveva i binari fuori dal filo: chiuso in M5 (25/12). Resta il suo sottopunto: in due copie su quattro non è riconosciuto, in nessuna il centrale.
- **Riempimenti piccoli e radi** (dopo la 0.5.0, Architetto TIMEMACHINE, 25/12): sotto `coverage.sparseArea` (10 mm²), con righe a più di circa 0,25 mm, non arrivano a `coverage.minDensity` e restano punto steso con fiducia bassa. Visto solo su stelle inventate di 3 mm; le 28 di 606 (3,8 mm, passo 0,25) sono giuste.
- **Rientranza tra le due gambe delle stelle di 606** (dopo la 0.5.0, Architetto TIMEMACHINE, 25/12): manca in 2 su 28 (stelle 1 e 8), il fondo è un lato solo; nelle altre c'è ma è meno profonda, in media di 0,2 mm su 0,6. Causa: subito sotto il vertice il filo passa da una gamba all'altra con due punti di 0,2 mm, in piano entro la griglia del DST (`LEVEL` 0,11 mm); letti come pezzi di riga, incollano le due mezze righe in una riga intera (17 stelle su 28). Nelle stelle 1 e 8 della rientranza resta meno di `outline.smallTolerance` (0,15 mm), e la semplificazione la toglie. Non è la riga più bassa: lì le due gambe sono già separate.
- Spigoli dei binari dove l'originale è morbido: più di uno su tre (provato il 25/12 con `shape.bezierTolerance` 0,04–0,08: calano del 10–30%, ma si perdono spigoli veri, la L di 507 e i vertici in obliquo). Serve una regola per gli spigoli, non una tolleranza: dopo la 0.5.0. Con la stessa regola: 010 record 1411, falce di 14 punti, uno spigolo rifatto 0,3 mm fuori dal filo, più marcato che in f524d75; accettato dal Signor Poletti (25/12), l'originale lì è disordinato.
- `mitred` a 120°: punta tronca di 0,8 mm, perché le ultime passate corte della punta sono prese per mozziconi di tragitto.
- Tatami in un rettangolo stretto (12 mm) con sottopunto incrociato a 45° o 135°, cucito dal Designer: le righe di sottopunto parallele alla copertura si mescolano a lei e il tipo o l'angolo escono sbagliati.
- `circular` in una sagoma allungata esce `contour`; `contour` in una sagoma convessa esce `spiral` (il Designer li cuce quasi uguali).

## 7. Domande e richieste

### 7.1 Domande per il Signor Poletti

Tutte risposte il 04/12 (§0.1): D1 → a (compensazione protetta con `nova.edited`), D2 indicazione e non limite, D3 → a (paillettes nella provenienza), D4 solo file pubblicabili nel repository pubblico, D5 colori `TC` quando ci sono. Nessuna domanda aperta.

### 7.2 Richieste per l'Architetto NOVASTITCH

Riferimento: standard NSD, SPEC 1.0 (bozza), `nova.schemaVersion = 1`; codice di NOVAstitch Designer al commit `b8c786a`. Il testo completo da incollare è in `claude/TIMEMACHINE-RICHIESTA-PER-ARCHITETTO-NOVASTITCH-RD1-RD6.md` (documento del progetto).

| N. | Richiesta | Stato dopo la lettura del codice |
|---|---|---|
| **RD1** (A3) | Spostare lo schema nel repository dello standard con nomi neutri: `schema/core.schema.json` (`$id` `urn:nsd:schema:core`) e `schema/nsd.schema.json` (`$id` `urn:nsd:schema:nsd`). Il generatore resta nel Designer; il CI del Designer controlla che lo schema generato sia uguale a quello dello standard (moduli 0 e a, test a.8, a.17) | **Fattibile**: lo fa l'Operaio TIMEMACHINE M0 copiando i file; NOVASTITCH poi cambia `$id` e test (modulo a). `nsd.schema.json` è scritto a mano, solo `core` è generato |
| **RD2** (R1) | Confermare la tabella del §2.6, valori **[D]**. In particolare: `spacing` del satin = distanza tra penetrazioni consecutive sullo stesso binario; `zigzagUnderlaySpacing` misurato allo stesso modo; una passata di contorno = primo binario in avanti e secondo all'indietro; ordine dei sottopunti nel satin; regola della lunghezza di `halfStitch` (0,5–1,5 mm dal primo punto); `lockScale` come percentuale delle figure; varietà (`split…Pattern`/`…Range`, `lengthPattern`/`offsetPattern`), `bisatin`, festone (`eStitch`), S/E interni alla colonna | **Confermata** il 04/12, con tre correzioni riportate al §2.6 |
| **RD3** (R2) | Riga di comando `.nsd` → DST | **Esiste già:** `novastitch convert disegno.nsd disegno.dst` (fino al 25/11 si chiamava `filum`) legge un JSON (qualunque estensione) e scrive il DST; il rifiuto del test a.12 riguarda solo l'**uscita** `.nsd`. Il 04/12 NOVASTITCH conferma: nome `novastitch`; i campi sconosciuti non disturbano; il binario Linux arriva dalla build tecnica 0.3.0-4 in una pre-release pubblica con tag `cli-v…` |
| **RD4** (R3) | Convenzioni dell'esportazione DST | **Già vero** al commit `b8c786a`: rasafilo = 3 salti (+2,+2)(−4,−4)(+2,+2); salti oltre 12,1 mm spezzati in salti con punto d'ancoraggio; origine = `options.origin`, altrimenti il centro dell'ingombro; intestazione `LA` (16 caratteri), `ST`, `CO` (cambi colore + stop), `±X/±Y`, `AX/AY`, `MX/MY` = 0, `PD` = `******`. **Confermato** il 04/12 sul `main` di quel giorno |
| **RD5** | Accettare che un oggetto importato nasca con i parametri di compensazione in `nova.edited` (D1 → a, 04/12), e confermare i nomi dei parametri da mettere (§2.5) | **Confermato** il 04/12, più i nomi `secondRail.*`; deciso tessuto `cotton` e filo 40 (§1.3) |
| **RD6** (facoltativa) | Comando «Cambio colore → stop» nella lista di sequenza (§2.6, correzione degli stop) | **Fattibile** (modulo b); parte dopo la release 0.5.0, cioè adesso |
| **RD7** | «Importa e riconosci»: usare il modulo WebAssembly; mostrare la confidenza e offrire le `alternatives` sugli oggetti incerti | **Fattibile**, risposta del 04/12 (NOVAstitch Designer `fc05e149`, release 0.5.0): comando in Studio (Assistito quando esisterà), avvisi in una finestra e nel pannello Problemi, segno sulla confidenza sotto 0,6 nella Sequenza, «Converti in…» da M3, test sulla provenienza; RD6 nello stesso lavoro. Ramo a parte, entra nella **release 1.0** di NOVAstitch Designer. **Distribuzione:** un file `.tgz` di `nsd-recognize-wasm` allegato a una release di `nsd-format` con tag `engine-v…` (creata da M2 in poi), fissato per versione esatta nel `package.json` di NOVAstitch Designer; niente npm |

## Appendice A — Raccolta dei DST di prova

Cartella `engine/tests/dst/<NNN>-<nome>/`, nel repository pubblico: il Signor Poletti fornisce solo file che chiunque può vedere (D4, 04/12). Ogni cartella contiene:

- `disegno.dst`;
- `info.json` (`{programma, versione, macchina, autore, licenza, note}`, più il facoltativo `eccezioni`: `{"<controllo>": "motivo"}` per un difetto noto del file, per esempio `{"AX/AY": "la macchina scrive 0 per un disegno che non torna all'inizio"}`; con un'eccezione il test pretende l'avviso corrispondente invece di fallire);
- se è nota, `verita.json`: per ogni oggetto in ordine di cucitura, il tipo e ciò che si sa (forma, sottopunto, fermature, densità, lunghezza, angolo, larghezza, rasafilo, stop). Formato: `schema/verita.schema.json`, esempio `examples/verita.json` (il disegno di `esempio.dst`). Bastano anche solo le cose che lei sa: obbligatori sono solo `n` e `tipo`. Un appliqué è **un solo oggetto** (posizionamento, fissaggio e copertura), come il tipo NSD `applique`, qualunque siano gli stop o i cambi colore al suo interno. Se il programma conta gli angoli in senso orario (programma d'origine), `verita.json` lo dice con `verso_angolo: "orario"`.

| Gruppo | Cosa | Quanti | Serve a | Quando |
|---|---|---|---|---|
| 1 | DST da programmi diversi (Wilcom, un programma professionale generico, Hatch o Embird, Ink/Stitch, PE-Design), anche semplici | 6–8 | Varianti di intestazione, rasafili, fermature | **M1**: subito dopo l'approvazione |
| 1b | I 4 campioni di embroidery-ksy, già pubblicabili (MIT, da EmbroidePy/samples): `random1-wilcom.DST`, `random1-premier.dst`, `random1-me.dst`, `spiralbox-wilcom.DST`, con `info.json` e la NOTICE di EmbroidePy | 4 | Tre programmi che la raccolta del Signor Poletti non ha | M1 |
| 2 | DST salvati o modificati da una macchina (chiavetta, dischetto) | 2–3 | Intestazioni e varianti delle macchine | M1 |
| 3 | File rovinati veri, se ne ha (troncati, intestazione strana) | quanti ne ha | L.4–L.6 | M1 |
| 4 | Disegno grande, oltre 100.000 punti | 1–2 | Prestazioni | M1 |
| 5 | Digitalizzati da lei, con `verita.json`: quadrato, cerchio e stella in tatami con e senza sottopunto; lettere in satin con sottopunto centrale, contorno e zigzag; punto steso dritto, curvo e triplo; fermature di stili diversi | 10–12 | Classificazione e parametri | **M3–M4** |
| 6 | Loghi reali a più colori (20.000–60.000 punti) | 3–5 | Verifica complessiva, indicatore del `manual` | M4 |
| 7 | Appliqué con stop; schiuma; paillettes se le usa | 1–2 ciascuno | Stop e cambi colore, paillettes | M4 |

**File PES e JEF** (M6): `engine/tests/formati/`, con la provenienza di ognuno nel suo `README.md`.

### A.1 Gruppi 5–7, file per file

Un DST per voce, digitalizzato da lei con il programma che usa di solito (meglio lo stesso per tutto il gruppo 5), con `info.json` e `verita.json`. Le misure sono indicative: conta che lei sappia cosa ha messo.

**Gruppo 5 — risposta giusta nota (`verita.json` obbligatorio), per M3–M4**

| N. | Disegno | Tipo | Sottopunto | Serve ai test |
|---|---|---|---|---|
| 5.01 | Quadrato 30 × 30 mm, angolo 45° | Tatami | Nessuno | C.8, F.3, P.3, P.5 |
| 5.02 | Lo stesso quadrato | Tatami | Perpendicolare | C.9, P.4 |
| 5.03 | Cerchio Ø 40 mm, angolo 0° | Tatami | Bordo + perpendicolare | C.9, F.3 |
| 5.04 | Stella a 5 punte, 50 mm | Tatami | Incrociato (due passate) | C.9 |
| 5.05 | Anello Ø 40 mm con buco Ø 15 mm | Tatami | Bordo | F.4, C.11 |
| 5.06 | Colonna dritta 40 × 4 mm | Satin | Nessuno | C.4, F.2, P.2 |
| 5.07 | Lettera «L» o «I», 25 mm | Satin | Centrale | C.5, S.4 |
| 5.08 | Lettere «ABC», 25 mm | Satin | Contorno | C.5, P.4 |
| 5.09 | Lettere «ABC», 25 mm | Satin | Contorno + zigzag | C.6, P.4 |
| 5.10 | Colonna curva larga 10–12 mm | Satin spezzato | Zigzag | C.7 |
| 5.11 | Linea dritta 50 mm, punto 2,5 mm | Punto steso | — | C.1, P.1 |
| 5.12 | Onda o spirale | Punto steso | — | F.1, C.1 |
| 5.13 | Linea dritta 50 mm | Punto triplo | — | C.10 |
| 5.14 | Sei piccoli quadrati 10 mm a punto steso, separati da rasafilo, ognuno con uno stile di fermatura diverso del suo programma | Punto steso | — | C.2, C.3, P.6 |
| 5.15 | Satin seguito da tatami nello stesso tratto, senza rasafilo | Satin + tatami | A piacere | S.5 |
| 5.16–5.19 | Alfabeti completi del programma d'origine, 25 mm: maiuscole e minuscole, senza grazie (5.16, 5.17) e con grazie (5.18, 5.19), un rasafilo tra le lettere. `verita.json` con tipo e sottopunto per lettera. L'uscita DST del programma d'origine è usabile liberamente (Signor Poletti, 06/12) | Satin | Lo stesso in tutto il file | M3.7, M4.3 |

Accanto agli alfabeti del programma d'origine, l'Operaio prepara file di verità dai font inclusi in NOVAstitch Designer, uno senza e uno con grazie, convertiti con `novastitch convert` (decisione del 06/12: entrambe le fonti).

**Gruppo 6 — loghi reali (`verita.json` facoltativo, basta il tipo per oggetto), per M4**

| N. | Disegno |
|---|---|
| 6.01–6.05 | 3–5 loghi a più colori, 20.000–60.000 punti, con lettering, riempimenti e contorni; meglio se di programmi diversi |
| 6.06 | Bandiera (13 strisce e bordo in satin, campo e 28 stelle in tatami), con `verita.json` e il disegno d'origine `verita.nsd` (Signor Poletti, 25/12) |

**Gruppo 7 — stop e casi speciali (`verita.json` con `stop_dopo` dove c'è uno stop), per M4**

| N. | Disegno |
|---|---|
| 7.01 | Appliqué: linea di posizionamento, stop, fissaggio, stop, copertura satin |
| 7.02 | Schiuma 3D: stop prima della schiuma, satin fitto sopra |
| 7.03 | Paillettes, solo se ha una macchina che le fa |
