# nsd-recognize-wasm

Motore di riconoscimento DST → NSD in WebAssembly. Legge un file DST e scrive un disegno NSD (`.nsd`). Il contratto è `spec/recognition/CONTRATTO.md` di [effepol/nsd-format](https://github.com/effepol/nsd-format), §3.8. Licenza MIT.

The DST → NSD recognition engine as WebAssembly: it reads a DST file and writes an NSD design. Contract: `spec/recognition/CONTRATTO.md` in [effepol/nsd-format](https://github.com/effepol/nsd-format), §3.8. MIT licence.

## Interfaccia / Interface

Costruito con `wasm-pack build --target web`: un modulo ES, senza bundler, adatto a un Web Worker. Si chiama `init()` una volta, poi le funzioni.

Built with `wasm-pack build --target web`: an ES module, no bundler needed, meant for a Web Worker. Call `init()` once, then the functions.

```js
import init, { recognize, recognizeWithIntermediates } from "nsd-recognize-wasm";

await init();

// bytes: Uint8Array of the DST; name: the file name; config: optional JSON text
// merged over the engine's defaults (spec/recognition/config.default.json).
const { nsd, warnings, summary } = recognize(bytes, "disegno.dst");

// The same, plus the text of every intermediate file:
// stitches, segments, classified, shapes, objects.
const all = recognizeWithIntermediates(bytes, "disegno.dst", '{"read":{"trimJumps":4}}');
```

| Campo / Field | Tipo / Type | |
|---|---|---|
| `nsd` | `string` | Il testo del `.nsd` / the text of the `.nsd` |
| `warnings` | `{ code, message, record? }[]` | Avvisi di tutti i passi / warnings of every step |
| `summary` | `{ records, stitches, objects, manualObjects, manualStitches, meanConfidence }` | Il `summary` della provenienza nel `.nsd` |
| `stitches` … `objects` | `string` | Solo con `recognizeWithIntermediates` / only with `recognizeWithIntermediates` |

Un errore (DST illeggibile, configurazione non valida) si lancia come stringa. Nessuna rete, nessun thread, nessuna validazione degli schemi dentro il modulo.

An error (unreadable DST, invalid configuration) is thrown as a string. No network, no threads, no schema validation inside the module.

Stessi byte del motore nativo (`dst2nsd`), per ogni file: è il test A.1 del contratto.

Same bytes as the native engine (`dst2nsd`) for every file: test A.1 of the contract.
