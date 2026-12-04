NSD — Needlework Source Design

An open format for editable embroidery designs

extension: .nsd · status: draft 1.0 ·  working name

Objective is an universal embroidery file format: a working format and machine format ready for automation integration, machine vision and self correcting layer: An open format i hope the industry will accept, improve on to substitute obsolete dst

Why

Machine embroidery files (DST, PES, EXP, JEF…) only hold stitches: where the needle goes, where it jumps, where it trims. They are the final output a GCODE. The design those stitches come from — shapes, stitch direction, density, underlay, fabric — stays locked in each digitizing program's proprietary format: switch programs and you start over, and nobody can read their own designs without the program that made them.

NSD will be the source design format: everything needed to regenerate, edit and understand an embroidery design, written openly and documented.

Principles
Open. The specification is public (CC BY 4.0); schema and sample code are free (MIT), including for machine makers and closed-source software.
Readable by people, clankers and machines. Indented JSON text, clear field names, millimetres, clean numbers (at most 6 decimals). Open a file in a text editor and understand it.
Validatable. A public JSON Schema defines exactly what a valid file is.
Extensible without breaking anything. A reader that meets a field it does not know keeps it untouched and writes it back. Any program can add its own data in a namespace of its own, without asking and without disturbing others.
Neutral. The format belongs to no single program. It comes from NOVAstitch Designer https://github.com/effepol/NOVAstitch-designer , its reference implementation, but decisions are made by an open group.
Ready for the future. The format keeps room for data machines do not use today but might tomorrow (see below), so what is written today is not lost.

What it is and is not
It is a design's working file: vector shapes, each object's stitch type and parameters, sewing order, threads, hoop, fabric, production data.
It is not (yet) a machine file: turning parameters into stitches needs a digitizing engine. A file that future machines can edit directly, with computed stitches, is a future goal.
Future directions (data the format will keep room for)
A computed, machine-editable stitch plan beside the source design.
Per-segment or per-stitch machine settings: speed, thread tension, presser-foot height, needle.
Threads: kind (standard, metallic, wool…), weight, maker's catalogue and code, expected consumption.
Special devices: sequins, cording, chenille, beads, laser cutting, boring.
Production: stabilizer, topping, operator instructions, cap and special frames, multi-head.
Embedded previews and notes for the human or robotic operator.

Automation and integration (long-term goal)
The ultimate goal is for .nsd to become the document that connects the whole embroidery cycle, not just the design: one open file that travels with the job from design to finished garment, read and enriched by every actor.

Machine and operator, human or robotic. The file says what to sew, with which threads, on which fabric and frame, in which order; the operator (or a robot that loads frames, changes threads, lays foam and appliqué) finds the instructions there and records what was done.
Inventory. Threads (brand, code, expected metres), stabilizers, toppings, garments and blanks: the file declares what is needed, the management system checks stock and reserves materials.
Machine vision. A camera finds where the garment sits in the frame and registers the design, inspects the embroidery during and after sewing (missing stitches, thread breaks, distortion) and compares it with the design.
Self-correction. What vision measures (how much the fabric pulls, how much a column shrinks) goes back into the file as measured data: the program corrects compensation and density for the next job, and over time every fabric has proven values, not estimates.
Traceability. Job status, machine used, times, real consumption, passed checks: the history stays in the file and in the systems that read it.

The format gets there in layers: every layer is optional, a program uses only the ones it needs and keeps the others untouched. The names of these layers are already reserved in the specification (SPEC.md, section 12), so nobody takes them for something else.

SHORT TERM OBJECTIVES:
TIME MACHINE - A motor that translates production ready .dst files to editable .nsd files, open source and easy enough to be integrated in other apps, workflows, etc.
STATUS: planned, slop coding in progress

Governance

An open group governs the format: anyone can propose a change; the group decides (at first the founder and regular contributors; later the developers and makers who adopt it). See GOVERNANCE.md.

Documents
SPEC.md — technical specification: how to write and read a .nsd.
schema/ — JSON Schema (draft 2020-12) to validate files.
examples/ — sample files, all valid.

Founder: effepol.

## Licenze / Licences

I testi (SPEC, README, GOVERNANCE e i documenti `.md` di `spec/`) sono rilasciati con licenza CC BY 4.0: vedi [LICENSE-SPEC](LICENSE-SPEC).
Schema, esempi e codice sono rilasciati con licenza MIT: vedi [LICENSE](LICENSE).
L'implementazione di riferimento, NOVAstitch Designer, è un programma separato con licenza GPL-3.0 (derivato da Filum di benkl).

The texts (SPEC, README, GOVERNANCE and the `.md` documents in `spec/`) are licensed under CC BY 4.0: see [LICENSE-SPEC](LICENSE-SPEC).
Schema, examples and code are licensed under MIT: see [LICENSE](LICENSE).
The reference implementation, NOVAstitch Designer, is a separate program licensed GPL-3.0 (a fork of benkl's Filum).
