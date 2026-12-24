# 5. THE PICTURES: BEFORE, NSD, AFTER

(1) DST before: the stitches of the original file.
(2) NSD: the objects Time Machine recognized. Blue = satin, green = fill, black = running
stitch, ochre = stitches not recognized (`manual`).
(3) DST after: the `.nsd` sewn again by NOVAstitch Designer.

## 5.1 Badge (file 605), engine {{605.motore}}

![](605.png "1:0.018,0.055 2:0.355,0.055 3:0.691,0.055")

From the {{605.punti_prima}} stitches of the DST, Time Machine gets {{605.oggetti}} objects,
drawn with {{605.nodi}} nodes: {{605.satin}} satins, {{605.fill}} fills, {{605.running}}
running stitches. Stitches not recognized: {{605.manual}}%.

![](605-lettere.png)

Up close, in the same order: R, A and C are satin columns. The lines across them are the
direction lines. Where two columns meet, the blue is darker. The columns of one letter are
in a «Divide and direct» group: this file has {{605.gruppi}}.

| Stitches | {{605.punti_prima}} -> {{605.punti_dopo}} |
| Trims | {{605.tagli_prima}} -> {{605.tagli_dopo}} |
| Area in common | {{605.area}}% |
| Direction | {{605.direzione}}° average error |
| Extra thread | {{605.in_piu_mm}} mm |
| Missing thread | {{605.in_meno_mm}} mm |

There are more trims by choice. Time Machine writes no objects whose only purpose is to move
the thread: the `.nsd` stays clean, and removing the extra trims is up to the program that
sews.

## 5.2 The same badge, four versions

![](605-versioni.png "1:0.014,0.065 2:0.264,0.065 3:0.514,0.065 4:0.764,0.065")

(1) M2: {{605-versioni.M2_oggetti}} objects, {{605-versioni.M2_nodi}} nodes, {{605-versioni.M2_manual}}% not recognized. Sewn again it equals the DST, but it cannot be edited: every node is a stitch.
(2) M3: {{605-versioni.M3_oggetti}} objects, {{605-versioni.M3_nodi}} nodes, {{605-versioni.M3_manual}}% not recognized. It sees satins, not fills.
(3) M3B: {{605-versioni.M3B_oggetti}} objects, {{605-versioni.M3B_nodi}} nodes, {{605-versioni.M3B_manual}}%. The method changes: covers first.
(4) M4: {{605-versioni.M4_oggetti}} objects, {{605-versioni.M4_nodi}} nodes, {{605-versioni.M4_manual}}%. It adds the stagger of the fill rows.

## 5.3 Serif alphabet (file 612), engine {{612.motore}}

![](612-lettere.png "1:0.016,0.13 2:0.352,0.13 3:0.689,0.13")

Every letter is a «Divide and direct» group: stems and serifs are columns of their own, and
the cuts say where they meet. {{612.gruppi}} groups, {{612.satin}} satins, {{612.nodi}}
nodes.

| Stitches | {{612.punti_prima}} -> {{612.punti_dopo}} |
| Trims | {{612.tagli_prima}} -> {{612.tagli_dopo}} |
| Area in common | {{612.area}}% |
| Direction | {{612.direzione}}° average error |

![](612-versioni.png "1:0.014,0.13 2:0.264,0.13 3:0.514,0.13 4:0.764,0.13")

(1) M2: {{612-versioni.M2_oggetti}} objects, {{612-versioni.M2_nodi}} nodes.
(2) M3: {{612-versioni.M3_oggetti}} objects, {{612-versioni.M3_nodi}} nodes. Everything is recognized, but the shapes get tangled: the `manual` percentage alone is not enough to judge.
(3) M3B: {{612-versioni.M3B_oggetti}} objects, {{612-versioni.M3B_nodi}} nodes, clean columns and serifs.
(4) M4: {{612-versioni.M4_oggetti}} objects, {{612-versioni.M4_nodi}} nodes. Same shapes; now every letter also says that all its underlay is sewn first.

## 5.4 Tatami square (file 501), engine {{501.motore}}

![](501-alto.png "1:0.018,0.09 2:0.355,0.09 3:0.691,0.09")

| Stitches | {{501.punti_prima}} -> {{501.punti_dopo}} |
| Trims | {{501.tagli_prima}} -> {{501.tagli_dopo}} |
| Area in common | {{501.area}}% |
| Direction | {{501.direzione}}° average error |

![](501-versioni.png "1:0.014,0.065 2:0.264,0.065 3:0.514,0.065 4:0.764,0.065")

(1) M2: {{501-versioni.M2_nodi}} nodes.
(2) M3: {{501-versioni.M3_nodi}} nodes, {{501-versioni.M3_manual}}% not recognized. Tatami was not there yet.
(3) M3B: {{501-versioni.M3B_oggetti}} object, {{501-versioni.M3B_nodi}} nodes, with angle, row spacing and stitch length.
(4) M4: {{501-versioni.M4_oggetti}} object, {{501-versioni.M4_nodi}} nodes. It adds the stagger of the rows.
