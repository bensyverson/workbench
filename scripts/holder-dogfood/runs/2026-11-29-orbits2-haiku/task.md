# The task: a language of orbits that play other people's instruments

Build, on paper, a small language with the kit. A Program in it draws circles that turn, and each time a marker on a circle passes the top it plays something on an instrument. The instruments are Programs of other languages, and not all of one language. You write the Dialect, the Grammar, the part of the runtime that plays, and three files; nothing is run.

What a person says with it:

- **Instruments.** A Program names the instruments it plays: one or more, each a Program of another language (the two below, or any other built with the kit that takes events). Nothing limits how many.
- **Orbits.** A named circle with a radius and a period in beats.
- **Markers.** A marker sits on an orbit at an angle. When it passes the top it plays one thing on one instrument: the person says which instrument, which of the things that instrument can be told to do, and with what values. Several markers may play the same thing on the same instrument.

The other languages, as their own pages describe them (you do not write these):

- `tone`, imported as `import { tone } from "tone"`: `tone("<name>").wave("<sine | saw>")`. Input `note`, an event of `{ pitch: a number, velocity: a number, 1 when left out }`. Input `bend`, a value (a number). Output `audio`, a value.
- `drums`, imported as `import { drums } from "drums"`: `drums("<name>").pad("<kick | snare | hat>", { decay: <seconds> })`. Input `hit`, an event of `{ drum: "kick", "snare" or "hat" }`. Output `audio`, a value.
- `desk`, imported as `import { desk } from "desk"`: `desk("<name>")`. It is a workbench language: a Program of it holds other Programs as its parts and is the only kind of Program that makes Programs run together. Its calls are the ones `draft-api.md` gives for a workbench Program. Leave what it shows on screen out.

The three files:

1. An orbits Program alone, with one `tone`: two orbits, three markers.
2. The one file a person opens to hear it: an orbits Program whose markers play a `tone` and a `drums` (notes on the one, kicks and snares on the other), and both are heard doing what the markers say.
3. As 2, with a second `tone`, so the markers play three instruments. Everything arrives as the markers say, except that what is played on the `drums` arrives one step late.

Mistakes to refuse, each with a message that says what to write: a marker on an orbit the Program does not declare; a marker that plays an instrument the Program does not name; a thing the instrument cannot be told to do; a value the instrument does not take for it, or a needed one left out; an orbit with no marker; a period of zero; and, in files 2 and 3, something a marker plays that reaches no instrument.
