# AUTO trasporti: before and after «Optimise design»

Made for the manual of [nsd-format](https://github.com/effepol/nsd-format). Saved, optimised and exported by NOVAstitch Designer 0.7.1-prova-strumenti.5.

| | trims | travel with the thread cut | thread in sight |
|---|---|---|---|
| before (`auto-trasporti-prima.nsd`, `.dst`) | 14 | 92.5 mm | 11.5 mm |
| after (`auto-trasporti-dopo.nsd`, `.dst`) | 1 | 0 mm | 16.5 mm |

Pictures: `auto-trasporti-before-after.png` (English), `auto-trasporti-prima-dopo.png` (Italian). The one trim left is the one at the end of the design.

The letters come from the font AGS Γαραμου (Garamond), SIL Open Font License 1.1: see `LICENSE-AGS-Garamond.txt`.

## Checked for the manual (25/12)

Counted on the two `.dst` files with NOVAstitch CLI 0.7.1-prova-strumenti.4.1 (`info`) and by reading the jumps:

- trims: 14 before, 1 after (the last one, at the end of the design);
- travel with the thread cut: 92.5 mm before (the 13 trimmed moves between parts, the 14th trim being the one at the end; the first move to the first stitch and two short jumps without trim not counted), 0 after.

Both agree with the table above. Thread in sight grows from 11.5 to 16.5 mm: the price of the hidden passages, to be said in the caption.

Source: NOVAstitch-designer, branch figura-nsd, commit c0d2d218. Licence of the letters: `LICENSE-AGS-Garamond.txt` (SIL OFL 1.1), to keep next to the files.
