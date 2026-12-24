# 8. LIMITS AND OPEN DEFECTS

## 8.1 What it does not do

- Motifs, meanders and random stitches do not become fills with their own method. With no type close enough, they stay running stitch or `manual`.
- Sequins have no place in the format yet: they are noted in the extension.
- An intended stop and a colour change are the same command in DST. The engine always writes a colour change.
- The fabric is not in the file: the `.nsd` says cotton and 40 weight thread, which leave the density unchanged.
- There are more trims than in the original, by choice (chapter 2).

## 8.2 Known defects

| Defect | Cause |
|---|---|
| Small, sparse satins below the bench threshold | A few rows out of phase are enough to lose area |
| Tip cut short by 0.8 mm in `mitred` corners at 120° | The last passes, short ones, are taken for the start of a travel |
| Letters M and H with sparse passes (018) | The rails of the middle V leave the thread by 2-3 mm |
| Crossed tatami in a 12 mm rectangle | The underlay rows parallel to the cover get mixed up with it |
| `circular` in an elongated shape comes out as `contour` | Sewn, the two are almost equal; the same holds for `contour` and `spiral` in a convex shape |
| The outline of a spiral bulges by 5.1 mm (019) | The curve is checked against the shape only at its nodes, not in between: 173 mm of extra thread |
| 40 mm of thread in sight after a line (019) | The `join` starts from the wrong end: two mistakes in how it is chosen |
| 601 changes when its points shift unevenly by 0.1 mm, as conversions by other programs do | Some objects sit right on a threshold; which one is still to be found |
| A foam cap sewn attached to its column | It is not an object of its own, and the rule looks for one |
| A handle longer than its segment (605, crossbar of the A) | The rail goes past its last node and comes back: it shows as a small spike |

The current list is in the contract, §6. Anyone who finds a file that comes out badly can
open an issue on the repository, with the file, if it can be published, and what was
expected.
