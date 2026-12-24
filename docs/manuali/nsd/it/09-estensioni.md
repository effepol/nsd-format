# 9. ESTENSIONI E VERSIONI

## 9.1 I campi sconosciuti

(1) Chi legge DEVE accettare campi che non conosce, a ogni livello.
(2) Chi riscrive il file DEVE lasciarli com'erano: stesso valore, stesso posto.

Un programma vecchio può quindi aprire e salvare un file nuovo senza rovinarlo.

## 9.2 Dati propri

Chi aggiunge dati suoi usa una chiave con un dominio rovesciato che controlla:

```
"nova": { "schemaVersion": 1,
          "ext": { "com.example.sequins": { "cups": 2 } } }
```

Per il documento il posto è `nova.ext`; in un oggetto o in un filo la chiave va
direttamente lì. Le chiavi senza punto sono riservate allo standard. Non serve chiedere
permesso a nessuno.

Il motore Time Machine fa così: scrive da quali punti viene ogni oggetto in
`io.github.effepol.recognition`.

Un'estensione utile a molti si può proporre per lo standard. Se è accettata prende un nome
semplice in una versione successiva.

## 9.3 Le versioni

| `version` | La struttura del documento. Sempre 1 |
| `nova.schemaVersion` | Il modello dei dati. Oggi 1 |

- Un campo facoltativo in più è una modifica compatibile: `schemaVersion` non cambia.
- Un campo tolto, rinominato o con un altro significato alza `schemaVersion` di 1, con una migrazione pubblicata.
- Chi trova una `schemaVersion` più alta della sua DEVE aprire il file in sola lettura, o rifiutarlo dicendo perché.
- Chi ne trova una più bassa converte in memoria, e scrive la versione nuova solo quando l'utente salva.

## 9.4 Nomi riservati

Tenuti da parte per il futuro; oggi nessuno li può usare per altro:

| `plan` | Il piano dei punti, modificabile a bordo macchina |
| `machineData` | Velocità, tensione, piedino, ago per ogni tratto |
| `devices` | Paillettes, cordoncino, ciniglia, laser |
| `production`, `job`, `inventory` | Istruzioni, lavoro in corso, materiali |
| `vision`, `measured` | Registrazione con telecamera, misure sul ricamo vero |
| `preview`, `history` | Anteprima, tracciabilità |

L'elenco completo è nella SPEC, §12. Chi ne ha bisogno adesso usa un'estensione.
