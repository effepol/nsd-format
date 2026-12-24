# 9. EXTENSIONS AND VERSIONS

## 9.1 Unknown fields

(1) A reader MUST accept fields it does not know, at every level.
(2) A program that writes the file back MUST leave them as they were: same value, same place.

An old program can therefore open and save a new file without damaging it.

## 9.2 Data of your own

A program that adds its own data uses a key with a reversed domain it controls:

```
"nova": { "schemaVersion": 1,
          "ext": { "com.example.sequins": { "cups": 2 } } }
```

For the document the place is `nova.ext`; in an object or a thread the key goes directly
there. Keys without a dot are reserved for the standard. No permission is needed.

The Time Machine engine does this: it writes which stitches each object comes from in
`io.github.effepol.recognition`.

An extension that many find useful can be proposed for the standard. If accepted, it gets a
plain name in a later version.

## 9.3 Versions

| `version` | The structure of the document. Always 1 |
| `nova.schemaVersion` | The data model. 1 today |

- One more optional field is a compatible change: `schemaVersion` stays the same.
- A field removed, renamed or given another meaning raises `schemaVersion` by 1, with a published migration.
- A program that meets a `schemaVersion` higher than its own MUST open the file read-only, or refuse it and say why.
- A program that meets a lower one converts it in memory, and writes the new version only when the user saves.

## 9.4 Reserved names

Set aside for the future; nobody may use them for anything else today:

| `plan` | The stitch plan, editable at the machine |
| `machineData` | Speed, tension, presser foot, needle for each segment |
| `devices` | Sequins, cording, chenille, laser |
| `production`, `job`, `inventory` | Instructions, job in progress, materials |
| `vision`, `measured` | Camera registration, measures on the real embroidery |
| `preview`, `history` | Preview, traceability |

The full list is in the SPEC, §12. A program that needs them now uses an extension.
