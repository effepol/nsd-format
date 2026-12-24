# 2. IL FILE

| Testo | JSON in UTF-8, senza BOM. Conviene indentare di 2 spazi. |
| Lunghezze | Millimetri |
| Angoli | Gradi |
| Numeri | Al massimo 6 decimali, senza zeri in coda: `11.4`, non `11.399999999999999`. Niente NaN né infinito. |
| Origine | L'angolo in alto a sinistra del telaio. x a destra, y verso il basso, come in SVG. |
| Angolo delle righe | Antiorario, come si vede sullo schermo: 45 è una riga che sale verso destra. |

Un punto fuori dal telaio è ammesso: il programma DOVREBBE avvisare.

Passando dal DST si gira la y delle coordinate, non l'angolo delle righe: quello è già
come si vede a schermo.

## 2.1 Un file completo

Un quadrato in tatami con il bordo a punto steso (`examples/minimal.nsd`):

```
{
  "version": 1,
  "name": "Minimal example",
  "threads": [
    { "id": "t1", "name": "Red", "color": "#cc1219",
      "brand": "Madeira Polyneon", "code": "1747", "weight": 40 }
  ],
  "hoop": { "name": "Hoop 100 × 100", "width": 100, "height": 100, "shape": "rect" },
  "fabric": "cotton",
  "objects": [
    { "id": "o1", "name": "Square", "thread": "t1",
      "paths": [ { "closed": true, "nodes": [
        { "p": [30, 30] }, { "p": [70, 30] }, { "p": [70, 70] }, { "p": [30, 70] } ] } ],
      "stitch": { "type": "fill" } },
    { "id": "o2", "name": "Outline", "thread": "t1",
      "paths": [ { "closed": true, "nodes": [
        { "p": [30, 30] }, { "p": [70, 30] }, { "p": [70, 70] }, { "p": [30, 70] } ] } ],
      "stitch": { "type": "running", "length": 2.5 } }
  ],
  "nova": {
    "schemaVersion": 1,
    "app": { "name": "Hand-written example", "version": "1.0" },
    "ext": { "org.example.note": "data of another program: readers keep it" }
  }
}
```

![](nsd-minimal.png "1:0.02,0.05 2:0.52,0.05")

(1) Gli oggetti del file.
(2) Cucito da NOVAstitch Designer. Passo, lunghezza e sottopunto del riempimento non sono scritti: valgono i predefiniti.
