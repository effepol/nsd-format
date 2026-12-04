# Motore di riconoscimento DST → NSD / DST → NSD recognition engine

## Italiano

Il motore legge un file da ricamo per macchina (DST) e lo traduce in un disegno NSD modificabile. Il contratto è in [`spec/recognition/CONTRATTO.md`](../spec/recognition/CONTRATTO.md); i formati intermedi sono in [`spec/recognition/schema/`](../spec/recognition/schema/). Licenza MIT.

Oggi (tappa M1) c'è il primo passo della catena: il lettore DST, che scrive `stitches.json` con tutti i record del file.

| Crate | Cartella | Cosa fa |
|---|---|---|
| `nsd-rec-model` | `crates/model` | Tipi degli intermedi, configurazione, scrittura del JSON |
| `nsd-rec-read-dst` | `crates/read-dst` | Lettore DST → `stitches.json` (passo 1) |
| `nsd-rec-testkit` | `crates/testkit` | Generatore di DST per i test (non pubblicato) |

**Compilare** (Rust 1.100, fissato in `rust-toolchain.toml`):

```sh
cd engine
cargo build
```

**Test:**

```sh
cargo test                                                    # tutti
cargo test --release -p nsd-rec-read-dst --test prestazioni   # tempi di lettura (G.2)
```

I DST reali stanno in `tests/dst/<NNN>-<nome>/`, con `disegno.dst` e `info.json` (`programma`, `versione`, `macchina`, `autore`, `licenza`, `note`). Il repository è pubblico: un file senza `licenza` fa fallire i test.

**Guardare un file:**

```sh
cargo run -p nsd-rec-read-dst --example dump -- disegno.dst > stitches.json
cargo run -p nsd-rec-read-dst --example dump -- disegno.dst config.json > stitches.json
```

Il riepilogo (record, blocchi, rasafili, avvisi) va sullo standard error. Non è la riga di comando `dst2nsd`, che arriva con la tappa M2.

## English

The engine reads a machine embroidery file (DST) and translates it into an editable NSD design. The contract is [`spec/recognition/CONTRATTO.md`](../spec/recognition/CONTRATTO.md) (Italian); the intermediate formats are specified in [`spec/recognition/schema/`](../spec/recognition/schema/). MIT licence.

Today (milestone M1) the first step of the chain exists: the DST reader, which writes `stitches.json` with every record of the file.

| Crate | Folder | Purpose |
|---|---|---|
| `nsd-rec-model` | `crates/model` | Intermediate types, configuration, JSON writing |
| `nsd-rec-read-dst` | `crates/read-dst` | DST reader → `stitches.json` (step 1) |
| `nsd-rec-testkit` | `crates/testkit` | DST generator for the tests (not published) |

**Build** (Rust 1.100, pinned in `rust-toolchain.toml`):

```sh
cd engine
cargo build
```

**Tests:**

```sh
cargo test                                                    # everything
cargo test --release -p nsd-rec-read-dst --test prestazioni   # reading time (G.2)
```

Real DST files live in `tests/dst/<NNN>-<name>/`, with `disegno.dst` and `info.json` (`programma`, `versione`, `macchina`, `autore`, `licenza`, `note`). The repository is public: a file without `licenza` fails the tests.

**Look at a file:**

```sh
cargo run -p nsd-rec-read-dst --example dump -- design.dst > stitches.json
cargo run -p nsd-rec-read-dst --example dump -- design.dst config.json > stitches.json
```

The summary (records, blocks, trims, warnings) goes to standard error. This is not the `dst2nsd` command line, which comes with milestone M2.
