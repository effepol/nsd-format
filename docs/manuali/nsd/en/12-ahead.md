# 12. KEEPING UP WITH WHAT COMES

Machine formats have carried the same things for decades: where the needle goes, where it
jumps, where the colour changes. Machines, software and shops have moved on around them. NSD
is made to change along with the trade, without asking anyone to throw their files away.

## 12.1 Where it is heading

Today an `.nsd` describes the design. The goal is one open file that follows the job from the
design to the finished garment, read and enriched by everyone who works on it:

| Who | What the file can carry for them |
|---|---|
| The operator, a person or a robot | What to sew, with which threads, on which fabric and hoop, in which order; what was done |
| The machine | Speed, tension, presser foot and needle for each segment; a stitch plan that can be edited at the machine |
| The stock | Threads with the metres expected, stabilizers, garments: what is needed and what to set aside |
| The camera | Where the garment sits in the hoop, so the design can be placed on it; what came out wrong |
| The next job | How much the fabric really pulled, how much a column shrank: measured values in place of estimates |
| Whoever has to answer for it | When it was sewn, on which machine, with which result |

These are goals, not features. Version 1.0 holds designs and presets. The names for the rest
are set aside (chapter 9), so nobody takes them for something else before they are defined.

## 12.2 A camera and a layer of corrections

One example of what could come. The first piece is sewn, and a camera looks at it. The outline
has landed 0.4 mm to the left of its fill, because the fabric moved between one colour and the
next. Today an operator sees it, guesses a value, and moves the design by hand.

The file could hold that measure instead: for each colour, how far it landed from where it
should, in x and in y. The next piece is sewn with the correction, the camera looks again, and
the measure gets finer.

The corrections would be a layer of their own, beside the design and not inside it. The shapes
stay the ones that were drawn. The same design can carry one set of corrections for a pique
polo on one machine and another for a cap on a second one, and taking the layer away gives the
original back.

None of this is defined yet. The names `vision` and `measured` are reserved for it.

## 12.3 What makes it possible

- The source, not the result. A file of stitches is tied to one size, one fabric, one density. Shapes and parameters can be sewn again when the fabric, the thread or the machine changes.
- Optional layers. Each new thing is added beside what is there. A program uses the layers it needs and keeps the others untouched.
- Unknown data survives. A program written today does not damage a file written in ten years: what it does not know, it writes back as it was.
- Try first, standardize later. Anyone can add data under a name of their own, without permission. What proves useful to many becomes part of the standard.
- Changes with a way across. An incompatible change needs a wide majority and comes with a published migration. A file does not become unreadable because the format has grown.

## 12.4 What will not change

- The specification stays public and the schemas free, for open and closed programs alike.
- The format belongs to no single program, not even the one it comes from.
- A machine format such as DST remains a valid output: whoever has a machine that reads only DST loses nothing by keeping the design in NSD.

## 12.5 What stays with the digitizer

A computer finds a short path better than any of us. The shortest path is not yet good
embroidery: that depends on the parameters, and the parameters come from experience on that
fabric and that machine.

In a file of stitches this knowledge is lost. In an `.nsd` it can be read: the density chosen,
the underlay, the compensation. With presets it can be kept, given a name, signed, and passed
on under the terms its author decides.

## 12.6 Who can push it forward

Anyone who meets something the format cannot say: a machine maker with a new device, a
programmer with a better engine, a shop with a way of working the file does not describe. The
way in is an extension or a proposal (chapter 13).
