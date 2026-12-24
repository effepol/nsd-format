# 8. I PRESET

Un `.nsd` può contenere impostazioni invece di un disegno: per salvarle, passarle a un
altro computer o a un'altra persona. L'estensione è la stessa; lo dice `content`.

```
{
  "version": 1, "content": "presets", "name": "Preset di prova",
  "threads": [], "objects": [],
  "presets": [
    { "type": "stitch", "id": "org.example.presets.tatami-soft", "rev": 2,
      "name": "Tatami morbido", "names": { "en": "Soft tatami" },
      "data": { "type": "fill", "method": "tatami", "rowSpacing": 0.45, "staggers": 4 } }
  ],
  "nova": { "schemaVersion": 1, "app": { "name": "Esempio", "version": "1.0" } }
}
```

`content` si guarda prima di tutto il resto, anche di `schemaVersion`. Chi non usa i
preset, o trova un valore che non conosce, NON DEVE aprire il file come disegno: dice che
cosa contiene e non lo tocca.

## 8.1 I tipi

| Tipo | Che cosa contiene `data` |
|---|---|
| `stitch` | Un tipo di punto con i suoi parametri |
| `variety` | Il disegno delle penetrazioni di un tatami o di un satin spezzato |
| `optimizer` | Le impostazioni dell'ottimizzatore |
| `hoop` | Un telaio, anche per cappellini (`kind: "cap"`) |
| `fabric` | Un tessuto: compensazioni, sottopunti, sovrapposizioni, stabilizzatore, ago |
| `threadChart` | Una cartella colori: una linea di un produttore con i suoi codici |

Un tipo di un altro programma ha un nome con il punto (`com.example.sequins`). Chi non lo
conosce lo dice e conserva il preset.

Applicare un preset `stitch` cambia solo i parametri che contiene, e non quelli in
`nova.edited` dell'oggetto.

## 8.2 Identità

Il nome è per le persone. Un preset si riconosce da `id`, `rev` e dall'impronta di `data`
(SHA-256 in forma canonica), che il programma calcola e non scrive.

| Stesso `id`, stessa impronta | C'è già |
| Stesso `id`, altra `rev` | Un'altra versione: si chiede se aggiornare |
| Altro `id`, stessa impronta | C'è già con un altro nome |
| Altro `id`, stesso nome | Si chiede se cambiare nome o sovrascrivere |

I preset di base di un programma li decide il programma, dai propri `id`: un file non può
bloccare un nome né sostituire un preset di base.

## 8.3 Le varietà

Una varietà cambia solo dove cadono i punti: sequenze o intervalli di lunghezza e di
sfalsamento, oppure un motivo inciso (`carve`). Applicarla sostituisce tutto il gruppo di
campi, anche quelli modificati a mano, perché la scelta si fa in quel momento.

| Tatami | `lengthPattern`, `offsetPattern`, `lengthRange`, `offsetRange`, `carve` |
| Satin | `splitLengthPattern`, `splitOffsetPattern`, `splitLengthRange`, `splitOffsetRange` |

Densità, compensazione e sottopunto restano com'erano. `family` dice solo sotto quale voce
mostrarla: `plain`, `weave`, `lines`, `geometric`, `animal`, `stone`, `plant`, `elements`,
`metal`, `edge`, `figure`. Un valore sconosciuto vale come nessuna famiglia. «Normale» non
è un preset: è il gruppo vuoto.

## 8.4 Telai, tessuti, cartelle colori

- Telaio: applicarlo scrive `hoop`, `nova.hoopKind` e `nova.hoopRef`.
- Tessuto: applicarlo scrive `fabric` dal suo `base`, mette i parametri negli oggetti e registra `nova.fabricPreset`. Il disegno conserva tutti i valori, quindi si cuce uguale anche senza il preset.
- Cartella colori: scegliere un colore copia nel filo colore, nome, codice e marca. Il disegno non resta legato alla cartella. Il titolo del filo non cambia.

## 8.5 Preset dentro un disegno: quale vince

Un disegno può portare con sé copie dei preset a cui si riferisce. Resta un disegno:
decide `content`.

Vincono sempre i valori scritti nel disegno. Un preset cambia qualcosa solo se una persona
lo applica. Per ritrovarne uno citato si cerca per `id`, in quest'ordine: nel disegno,
nella lista della persona, tra quelli di base. Se non si trova, il disegno resta com'è e
il riferimento anche.
