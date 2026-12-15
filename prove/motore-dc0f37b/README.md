# Prove del motore DST → NSD — commit dc0f37b

Uscite del motore di riconoscimento, solo per guardarle. Questo ramo non va unito in `main`.

- Motore: ramo `m3b/coperture`, commit `dc0f37b` (crate 0.3.0), CLI `dst2nsd`.
- Comando: `dst2nsd <nome>.dst -o <nome>.nsd --validate` con la configurazione predefinita.
- Livello: riconosciuto. Il motore a questo commit non ha ancora `--mode`. Le parti che non riconosce escono come oggetti `manual`, con i punti presi dal DST.
- Ogni `.nsd` è validato sugli schemi di `main`.
- Il DST di origine sta accanto, con lo stesso nome: `<nome>.dst` → `<nome>.nsd`.
- Il riconoscimento è a metà (M3B in corso): forme, tipi e angoli sono ancora provvisori.
