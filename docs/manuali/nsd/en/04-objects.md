# 4. OBJECTS AND SHAPE

## 4.1 Paths and nodes

The shape is a list of paths. A path has its nodes and is open or closed. A node has the
point `p` and, where the side is curved, the Bézier handles `i` (incoming) and `o`
(outgoing). They are absolute positions in millimetres, not offsets from the node.

```
{ "closed": false, "nodes": [
  { "p": [83.4853, 66.5147], "o": [75.9257, 58.9551] },
  { "p": [63, 75], "i": [63, 64.3091], "o": [63, 85.6909] },
  { "p": [83.4853, 83.4853], "i": [75.9257, 91.0449] } ] }
```

A node without handles is a corner. Two consecutive nodes without handles make a straight
side. In a fill, the inner paths are holes.

![](nsd-satin.png "1:0.016,0.045 2:0.352,0.045 3:0.689,0.045")

(1) A satin C: two paths, three nodes each. The handles are in red.
(2) The two paths are the rails. Each pair of nodes is a direction line.
(3) Sewn.

## 4.2 The fields of an object

| Field | Needed | What it says |
|---|---|---|
| `id` | yes | Unique in the file |
| `thread` | yes | The `id` of a thread |
| `paths` | yes | The shape |
| `stitch` | should | Stitch type and parameters (chapter 5). If missing: tatami |
| `name`, `visible`, `locked` | no | For the person editing |
| `start`, `end` | no | Where sewing starts and ends; if missing, the program decides |
| `trimAfter`, `stopAfter` | no | Trim or machine stop after the object |
| `ties`, `lock` | no | Lock stitches: at which ends and in which style |
| `link` | no | How to get to the next object |
| `minJump`, `minStitch` | no | This object's thresholds instead of the machine's |
| `along` | no | A travel that runs in the holes of another running stitch |
| `visitOf`, `span` | no | The object sews one stretch of another satin column (chapter 7) |
| `nova` | no | Data of the standard for the object (chapter 7) |

## 4.3 Order and links

The first object in the list is sewn first: later ones lie on top. There is no separate
order by colour.

- `link: "join"`: the needle gets to the next object sewing short stitches, no trim.
- `link: "jump"`: it jumps, no trim.
- Without `link` the program decides, by distance.
- `trimAfter: true`: always trim, even if the next object is close.

## 4.4 Lock stitches

`ties` says where: `both`, `start`, `end`, `none`. The style comes from `machine`; an object
that wants another one writes it in `lock`.
