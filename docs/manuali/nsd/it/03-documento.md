# 3. IL DOCUMENTO

| Campo | Serve | Che cosa dice |
|---|---|---|
| `version` | sì | Sempre 1 |
| `nova` | sì | Versione dello standard, programma che ha scritto il file, dati di documento (capitolo 7) |
| `threads` | sì | I fili (capitolo 6). Può essere vuoto |
| `objects` | sì | Gli oggetti, nell'ordine in cui si cuciono |
| `hoop` | conviene | Il telaio |
| `fabric` | conviene | Il tessuto: `cotton`, `denim`, `knit`, `pique`, `towel`, `cap`, `leather`… |
| `machine` | no | Limiti del punto, distanza di taglio, fermature, velocità |
| `options` | no | Opzioni per tutto il disegno |
| `name` | no | Il titolo |
| `content` | no | `design` se manca, o `presets` (capitolo 8) |
| `license`, `author`, `year` | no | Licenza e autore del disegno |
| `presets` | no | Copie dei preset usati dal disegno |

Un campo facoltativo che manca vale il suo predefinito, scritto nello schema.

## 3.1 Il telaio

`width` e `height` sono l'area che si può cucire, non il telaio esterno. `shape` è `rect`
o `oval`. Un telaio stondato è un `rect` con `cornerRadius`: chi non conosce il campo vede
un rettangolo. `outer` dà le misure esterne, solo come informazione.

## 3.2 La macchina

| Campo | Predefinito | Che cosa dice |
|---|---|---|
| `maxStitch` | {{schema.MachineSettings.maxStitch}} mm | Il movimento più lungo prima di spezzare il punto |
| `minStitch` | {{schema.MachineSettings.minStitch}} mm | I punti più corti si tolgono |
| `sewThrough` | {{schema.MachineSettings.sewThrough}} mm | Fin qui un collegamento non scelto da nessuno si cuce sempre |
| `trimDistance` | {{schema.MachineSettings.trimDistance}} mm | Oltre, il collegamento diventa un taglio |
| `ties` | sì | Fermature all'inizio e alla fine |
| `lockStart`, `lockEnd` | `halfStitch` | Lo stile delle fermature |
| `spm` | {{schema.MachineSettings.spm}} | Punti al minuto, per stimare i tempi |

## 3.3 Licenza e autore

`license` ha un'espressione SPDX (`"CC-BY-4.0"`), un testo libero, o tutti e due, e un
`url`. Se `license` manca, il file non dice niente sulla licenza: non vuol dire
che sia libero. Chi riscrive il
file DEVE conservare questi campi.
