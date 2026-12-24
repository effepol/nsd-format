# 1. WHAT IT IS

NSD (Needlework Source Design, extension `.nsd`) is the open format of the source design:
shapes, stitch type and parameters of every object, sewing order, threads, hoop, fabric.
Stitches are not in it: the program generates them from the parameters.

DST, PES and the other machine formats are the output. NSD is what gets edited.

## 1.1 One format, not only for designs

The same format also holds what goes around a design: hoops, fabric settings, thread charts,
stitches and tatami varieties, optimizer settings. These are presets (chapter 8): a file says
in one field whether it holds a design or presets, and everything else follows the same
rules.

NSD is also made to grow: chapter 12 says where it is heading and how it can get there
without breaking today's files.

## 1.2 Principles

- Open. The specification is public and the schemas are free, for closed programs and machine makers too.
- Readable. Indented JSON, clear names, millimetres. Open it in a text editor and it makes sense.
- Validatable. A JSON Schema says exactly what a valid file is.
- Extensible. A program that meets a field it does not know keeps it and writes it back unchanged.
- Neutral. It comes from NOVAstitch Designer, the reference program, but decisions are made by an open group.

## 1.3 This manual and the SPEC

The source is `SPEC.md`, with the schemas in `schema/`. The manual explains. Where the manual
and the SPEC differ, the SPEC is right and the manual has to be fixed. Specification 1.0 is
still a draft.

MUST, SHOULD and MAY have the meaning they have in the SPEC (RFC 2119).
