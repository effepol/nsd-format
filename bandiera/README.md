# bandiera: a flag, original design and its DST

From NOVAstitch Designer (0.6.0), designed in the program; given to the NSD test collection on 25/12/2026, public.

- `disegno.dst`: the DST the program writes from the design, before Optimise. SHA-256 4771cdb7c12d76c7c5687f20efc7678ceac31860f93f3a88c53d514fc06bcfbd, 49,196 bytes, 29 trims.
- `verita.nsd`: the design itself, the true shapes. SHA-256 f9e466304b343f84c5a8db8969f53bc8c3be4e101df5083a5cc89c21aee682e9. 43 objects: 28 stars and the blue field as fills (tatami, 0.25 mm, angle 0, underlay), 14 satins (7 red, 6 white, 1 gold), pullComp 0 on every satin. No start, end or link written; trimAfter on every object.

For the engine's collection: `engine/tests/dst/` with a `verita.json` made from `verita.nsd`.
