# 6. I FILI

```
{ "id": "t1", "name": "Red", "color": "#cc1219", "brand": "Madeira Polyneon",
  "code": "1747", "weight": 40 }
```

| `id` | Il nome con cui gli oggetti lo chiamano |
| `name` | Il nome del colore |
| `color` | `#rrggbb`: come appare a schermo |
| `brand`, `code` | Produttore e codice. Il codice è sempre testo: `"0010"` non è 10 |
| `weight` | Il titolo: 40 è lo standard, 60 è più sottile, 30 e 12 più grossi |
| `nova.kind` | `standard` o `metallic` |

Marca e codice identificano il filo; il colore è un'approssimazione. Un programma con il
proprio catalogo cerca prima per marca e codice.

Il titolo cambia ciò che si cuce: la densità si adatta allo spessore del filo.
