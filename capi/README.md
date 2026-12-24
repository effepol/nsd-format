# Satin ends: three objects for NOVAstitch Designer

Each .nsd holds one satin object, as engine 4f1e084 (branch m5/rifinitura, default configuration: route original, ends slant) writes it from the test collection: 602 record 250, 018 records 6071 and 6194. Each .cli-4.1.dst is that file converted with cli-v0.7.1-prova-strumenti.4.1 (SHA-256 abe63320…74565).

Last needle point of the converted file, against end (coordinates aligned on start):

| File | Rails (mm) | Spacing | end | Last point | Distance |
|---|---|---|---|---|---|
| 602-r250 | 46.2 / 83.5, 7 nodes | 0.41 | [88.8, 87.7] | [93.6, 86.3] | 5.00 mm |
| 018-r6071 | 8.9 / 8.0 | 0.81 | [186.2, 174.9] | [186.2, 175.4] | 0.50 mm |
| 018-r6194 | 11.4 / 10.4 | 0.80 | [182.3, 186.5] | [182.1, 186.7] | 0.28 mm |

end is on a corner of the end cap in all three. 602 r250 is a split satin that runs back over itself.

**Correction (24/12, NOVAstitch Designer):** the distances above are wrong. They were aligned on `start`, but with an underlay the first needle point is not on `start` (a CLI defect, being fixed). Measured from a separate reference, the last point is 2.31 mm (018 r6071), 2.01 mm (018 r6194) and 4.53 mm (602 r250) from `end`: at the middle of the cap. Cause: the last row of a split satin (`maxStitchLength`) has several stitches and the CLI stops on the middle one. Fixed in the next CLI.
