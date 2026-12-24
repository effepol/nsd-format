# 11. ESEMPI COMMENTATI

I file sono in `examples/`, licenza MIT.

## 11.1 minimal.nsd

Il file del capitolo 2: due oggetti e un'estensione. Da qui conviene partire per provare un
lettore.

## 11.2 Stemma.nsd

![](nsd-Stemma.png "1:0.02,0.035 2:0.52,0.035")

(1) Nove oggetti su otto fili. Verde: riempimenti. Blu: satin. Nero: punto steso.
(2) Cucito da NOVAstitch Designer.

- `Sky` si cuce per primo e sta sotto a tutto; `Badge ring` chiude il disegno.
- `Sun` è un riempimento `radial`, `Lake` uno `spiral`: stesso tipo, altro metodo.
- `Snow caps` ha due percorsi in un oggetto solo, uno per cima.
- `Cloud` è un punto steso triplo: `beanRepeats: 2`.
- `Badge ring` è un satin tra due binari chiusi: due cerchi di quattro nodi.

L'anello, senza i valori uguali ai predefiniti:

```
{ "name": "Badge ring",
  "stitch": { "type": "satin", "spacing": 0.4, "pullComp": 0.25,
              "centerWalk": false, "contourUnderlay": true } }
```

## 11.3 completo.nsd

Lo stesso disegno con i dati di documento e di editor:

- `nova.edited` su `Sky`: angolo e fermature cambiati a mano, che un preset non deve toccare;
- `hoopKind: "cap"` con `hoopRef`: un telaio per cappellino scelto dalla lista;
- `fabricPreset` con `id` e `rev`;
- un'immagine di riferimento (`references`), una griglia di toppe (`patchGroups`), una lezione in corso (`lesson`);
- un'estensione, `org.example.campo`.

Va bene per provare che un programma conservi ciò che non conosce.

## 11.4 presets.nsd

Nove preset, almeno uno per tipo: due punti, un ottimizzatore, tre telai (dritto, stondato,
cappellino), un tessuto, una varietà a mattoni e una cartella colori. `threads` e `objects`
ci sono e sono vuoti.

La varietà a mattoni è tutta qui: punti da 4 mm, una riga sì e una no sfalsata di metà.

```
{ "type": "fill", "maxStitchLength": 4, "offsetPattern": [0, 0.5] }
```
