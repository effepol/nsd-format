# Proposta: recognition / Proposal: recognition

Testo della proposta pubblica da aprire come issue «Proposta: recognition» (GOVERNANCE.md). Bozza dell'Architetto TIMEMACHINE (motore DST → NSD), 25/11/2026. Da aprire dopo l'approvazione del contratto e la prima uscita reale del motore (M2), così la proposta porta file veri.

---

## Italiano

**Cosa cambia.** Un nome riservato nuovo, `recognition`, facoltativo:
- a livello di documento, in `nova.recognition` (oggi `nova.ext["io.github.effepol.recognition"]`);
- a livello di oggetto, `objects[].recognition` (oggi la chiave `io.github.effepol.recognition` nell'oggetto).

Il contenuto è quello di `spec/recognition/schema/recognition.schema.json`, `$defs/document` e `$defs/object`.

**Perché.** Un `.nsd` nato da un file macchina (DST, PES…) non è un disegno digitalizzato a mano: è una **traduzione**, con perdite. Chi lo apre deve sapere:
- da quale file viene (nome, formato, impronta SHA-256);
- con quale motore, versione e soglie è stato tradotto;
- come passare dalle coordinate del file macchina a quelle dell'NSD e ritorno (`transform`);
- per ogni oggetto: quanto è sicuro il riconoscimento (confidenza 0–1), cosa si è riconosciuto e in cosa è stato tradotto, quali record del file d'origine copre, quali fermature, sottopunti e collegamenti sono diventati parametri, cosa è stato approssimato e quali altre traduzioni erano possibili.

Senza un nome comune ogni programma che importa file macchina inventa il suo, e un editor non può mostrare gli oggetti incerti né offrire «converti in satin» sui file di un altro programma.

**Esempio.** `spec/recognition/examples/esempio.nsd`: un punto steso con fermature e una colonna satin con sottopunto centrale, riconosciuti da un DST.

**Effetto sui file e sui programmi esistenti.** Nessuno:
- il campo è facoltativo, quindi è una modifica compatibile (SPEC §10): versione 1.1, `schemaVersion` invariato;
- chi non lo conosce lo conserva, come ogni campo sconosciuto (SPEC §9);
- i file scritti con l'estensione `io.github.effepol.recognition` si migrano spostando la chiave; il motore di riferimento legge entrambe le forme per una versione.

**Domande aperte per la discussione.**
1. `alternatives` contiene parametri completi di un altro tipo di punto: è dato della traduzione o va in un'estensione dell'editor?
2. `deviation` (scarto dei punti rigenerati) dipende dal motore usato per rigenerare: va accompagnato dal nome e dalla versione di quel motore?
3. Le paillettes e gli altri dispositivi, finché `devices` non è definito, possono stare in `recognition`?

## English

**What changes.** A new optional reserved name, `recognition`: at document level in `nova.recognition` (today `nova.ext["io.github.effepol.recognition"]`), at object level `objects[].recognition` (today the key `io.github.effepol.recognition` in the object). Content as in `spec/recognition/schema/recognition.schema.json`, `$defs/document` and `$defs/object`.

**Why.** An `.nsd` made from a machine file is a translation, with losses. Whoever opens it needs to know where it came from (file, format, SHA-256), which engine, version and thresholds made it, how to go from machine coordinates to NSD and back, and, per object, the confidence (0–1), what was recognised and what it became, which source records it covers, which ties, underlays and links became parameters, what was approximated and which other translations were possible. Without a common name every importer invents its own, and editors cannot show uncertain objects or offer "convert to satin" on another program's files.

**Example.** `spec/recognition/examples/esempio.nsd`.

**Effect on existing files and programs.** None: optional field, compatible change (SPEC §10: version 1.1, same `schemaVersion`); readers that do not know it keep it (SPEC §9). Files written with the `io.github.effepol.recognition` extension migrate by moving the key; the reference engine reads both for one version.

**Open questions.** (1) Do `alternatives` belong to the translation or to an editor extension? (2) Should `deviation` name the engine and version used to regenerate? (3) May sequins and other devices live in `recognition` until `devices` is specified?
