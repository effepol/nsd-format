# 6. THE THREADS

```
{ "id": "t1", "name": "Red", "color": "#cc1219", "brand": "Madeira Polyneon",
  "code": "1747", "weight": 40 }
```

| `id` | The name the objects call it by |
| `name` | The name of the colour |
| `color` | `#rrggbb`: how it looks on screen |
| `brand`, `code` | Maker and code. The code is always text: `"0010"` is not 10 |
| `weight` | The thread number: 40 is standard, 60 is finer, 30 and 12 are thicker |
| `nova.kind` | `standard` or `metallic` |

Brand and code identify the thread; the colour is an approximation. A program with its own
catalogue looks for brand and code first.

The weight changes what is sewn: density adapts to the thickness of the thread.
