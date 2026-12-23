# Motore di riconoscimento DST → NSD / DST → NSD recognition engine

## Italiano

Il motore legge un file da ricamo per macchina (DST, PES, JEF) e lo traduce in un disegno NSD modificabile. Il contratto è in [`spec/recognition/CONTRATTO.md`](../spec/recognition/CONTRATTO.md); i formati intermedi sono in [`spec/recognition/schema/`](../spec/recognition/schema/). Licenza MIT.

Oggi (tappa M2) la catena funziona da un capo all'altro, ma non riconosce ancora nulla: ogni tratto diventa un oggetto `manual`, con rasafili, salti, fili e telaio già tradotti.

| Crate | Cartella | Cosa fa |
|---|---|---|
| `nsd-rec-model` | `crates/model` | Tipi degli intermedi, configurazione, scrittura del JSON |
| `nsd-rec-read-dst` | `crates/read-dst` | Lettore DST → `stitches.json` (passo 1) |
| `nsd-rec-read-pes`, `nsd-rec-read-jef` | `crates/read-pes`, `crates/read-jef` | Lettori PES (e PEC) e JEF → `stitches.json` (passo 1) |
| `nsd-rec-read-common` | `crates/read-common` | Ciò che i lettori hanno in comune |
| `nsd-rec-segment` | `crates/segment` | Blocchi, tratti, strati e misure → `segments.json`; regioni dipinte → `regions.json` (passo 2) |
| `nsd-rec-classify` | `crates/classify` | Classificazione → `classified.json` (passo 3; in M2 solo lo scheletro) |
| `nsd-rec-shape` | `crates/shape` | Forme → `shapes.json` (passo 4; in M2 solo `manual`) |
| `nsd-rec-params` | `crates/params` | Oggetti NSD → `objects.json` (passo 5) |
| `nsd-rec-write-nsd` | `crates/write-nsd` | Scrittura del `.nsd` (passo 6); funzione `validate` |
| `nsd-recognize` | `crates/recognize` | La catena intera e `run_from` |
| `nsd-rec-cli` | `crates/cli` | Riga di comando `dst2nsd` |
| `nsd-recognize-wasm` | `crates/wasm` | Modulo WebAssembly |
| `nsd-rec-testkit` | `crates/testkit` | Generatore di DST e controlli per i test (non pubblicato) |

**Compilare** (Rust 1.100, fissato in `rust-toolchain.toml`):

```sh
cd engine
cargo build
```

**Test:**

```sh
cargo test                                                    # tutti
cargo test --release -p nsd-rec-read-dst --test prestazioni   # tempi di lettura (G.2)
cargo test --release -p nsd-recognize --test prestazioni      # tempi della catena (G.2)
```

I DST reali stanno in `tests/dst/<NNN>-<nome>/`, con `disegno.dst` e `info.json` (`programma`, `versione`, `macchina`, `autore`, `licenza`, `note`). Il repository è pubblico: un file senza `licenza` fa fallire i test. Un DST nuovo va aggiunto anche a `crates/wasm/tests/common/mod.rs` (test A.1), e poi `NSD_AGGIORNA_A1=1 cargo test -p nsd-recognize-wasm --test a1_nativo`.

I PES e i JEF di prova stanno in [`tests/formati/`](tests/formati/README.md).

**Convertire un file** (DST, PES o JEF: il formato si riconosce dai byte):

```sh
cargo run --release -p nsd-rec-cli --features validate -- disegno.dst -o disegno.nsd --validate
cargo run --release -p nsd-rec-cli -- disegno.dst -o disegno.nsd --dump intermedi/
cargo run --release -p nsd-rec-cli -- disegno.dst -o classified.json --stop-after classify
cargo run --release -p nsd-rec-cli -- disegno.dst -o disegno.nsd --from intermedi/classified.json
```

Codici d'uscita: 0 riuscito (anche con avvisi), 1 uso sbagliato, 2 file illeggibile, 3 difetto del motore. Gli avvisi vanno sullo standard error.

## English

The engine reads a machine embroidery file (DST, PES, JEF) and translates it into an editable NSD design. The contract is [`spec/recognition/CONTRATTO.md`](../spec/recognition/CONTRATTO.md) (Italian); the intermediate formats are specified in [`spec/recognition/schema/`](../spec/recognition/schema/). MIT licence.

Today (milestone M2) the chain runs end to end but recognises nothing yet: every run becomes a `manual` object, with trims, jumps, threads and hoop already translated.

| Crate | Folder | Purpose |
|---|---|---|
| `nsd-rec-model` | `crates/model` | Intermediate types, configuration, JSON writing |
| `nsd-rec-read-dst` | `crates/read-dst` | DST reader → `stitches.json` (step 1) |
| `nsd-rec-read-pes`, `nsd-rec-read-jef` | `crates/read-pes`, `crates/read-jef` | PES (and PEC) and JEF readers → `stitches.json` (step 1) |
| `nsd-rec-read-common` | `crates/read-common` | What the readers share |
| `nsd-rec-segment` | `crates/segment` | Blocks, runs, layers and measurements → `segments.json`; painted regions → `regions.json` (step 2) |
| `nsd-rec-classify` | `crates/classify` | Classification → `classified.json` (step 3; skeleton only in M2) |
| `nsd-rec-shape` | `crates/shape` | Shapes → `shapes.json` (step 4; `manual` only in M2) |
| `nsd-rec-params` | `crates/params` | NSD objects → `objects.json` (step 5) |
| `nsd-rec-write-nsd` | `crates/write-nsd` | Writing the `.nsd` (step 6); feature `validate` |
| `nsd-recognize` | `crates/recognize` | The whole chain and `run_from` |
| `nsd-rec-cli` | `crates/cli` | `dst2nsd` command line |
| `nsd-recognize-wasm` | `crates/wasm` | WebAssembly module |
| `nsd-rec-testkit` | `crates/testkit` | DST generator and checks for the tests (not published) |

**Build** (Rust 1.100, pinned in `rust-toolchain.toml`):

```sh
cd engine
cargo build
```

**Tests:**

```sh
cargo test                                                    # everything
cargo test --release -p nsd-rec-read-dst --test prestazioni   # reading time (G.2)
cargo test --release -p nsd-recognize --test prestazioni      # whole chain time (G.2)
```

Real DST files live in `tests/dst/<NNN>-<name>/`, with `disegno.dst` and `info.json` (`programma`, `versione`, `macchina`, `autore`, `licenza`, `note`). The repository is public: a file without `licenza` fails the tests. A new DST also goes into `crates/wasm/tests/common/mod.rs` (test A.1), then `NSD_AGGIORNA_A1=1 cargo test -p nsd-recognize-wasm --test a1_nativo`.

The PES and JEF test files are in [`tests/formati/`](tests/formati/README.md).

**Convert a file** (DST, PES or JEF: the format comes from the bytes):

```sh
cargo run --release -p nsd-rec-cli --features validate -- design.dst -o design.nsd --validate
cargo run --release -p nsd-rec-cli -- design.dst -o design.nsd --dump intermediates/
cargo run --release -p nsd-rec-cli -- design.dst -o classified.json --stop-after classify
cargo run --release -p nsd-rec-cli -- design.dst -o design.nsd --from intermediates/classified.json
```

Exit codes: 0 done (warnings included), 1 wrong use, 2 unreadable file, 3 engine defect. Warnings go to standard error.
