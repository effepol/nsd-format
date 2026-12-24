# 1. WHAT IT IS

Time Machine is a recognition engine. It reads a machine file (DST, PES, JEF) and writes
an `.nsd`: a design made of shapes, stitch types and parameters, which can be opened and
edited.

## 1.1 What is in a machine file, and what is missing

A DST is the output of a program, as G-code is for a milling machine: penetrations, jumps,
colour changes. The digitizer's decisions produced those stitches, but they are not in the
file: where one column ends and the next begins, which stitches are underlay, what the
density is, which stitches are only there to travel.

With the DST alone the design can be sewn again. To change its size, its fabric or one
letter, it has to be digitized again.

## 1.2 What it rebuilds

| From the stitches | In the .nsd |
|---|---|
| Dense zigzag | A satin column between two rails, with its direction lines |
| Parallel rows | A fill: outline, angle, row spacing, stagger |
| Single line | A running stitch, single or triple, with its stitch length |
| Stitches under a cover | The kind of underlay, as a parameter of the object |
| Tight stitches at one end | The style of the lock stitch, as a parameter of the object |
| Columns of one letter | A «Divide and direct» group |
| Jumps and colour changes | Trims, links, threads |

What it does not recognize stays a `manual` object: every node is a penetration.

## 1.3 Who it is for

- Anyone with an archive of DST files made with different programs who wants it in an open format.
- Anyone writing an embroidery program who wants to import machine files as editable designs.
- Anyone who wants to write an engine of their own: chapter 7 says where to start.

The engine is written in Rust, under the MIT licence. It comes as a command line
(`dst2nsd`), a library and a WebAssembly module. NOVAstitch Designer is the reference
program: it sews the `.nsd` files of the test bench.
