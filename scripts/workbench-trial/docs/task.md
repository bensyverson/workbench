# The task: an FM trio

You are given three finished packages, each in its own folder: `voice/` (an FM synth voice), `mixer/` (a three-channel mixer) and `keys/` (a step sequencer). Each folder's `README.md` says how a Program of that package is written and what views and Controls it has; `docs/packages/<package>.md` lists its outputs, inputs and frames. You change none of them.

Compose them into one finished workbench, in one file, `workbench.js`. The workbench is named `fm-trio`. This is what the person who asked for it wants:

**The instruments.** Three voices: `lead`, `pad` and `bass`. Each has its own filter cutoff, which the person can turn from 20 to 2000 hertz: the lead starts at 1200, the pad at 600 and the bass at 150. Turning one voice's cutoff must never move another's.

**The sequencer.** One sequencer, `seq`, that plays four steps round and round: key 60 at velocity 0.9, key 64 at 0.6, key 67 at 0.8, key 72 at 0.5. It plays the lead and only the lead: each step it plays becomes a note of the lead, the step's key as the note's pitch and its velocity as the note's level. The pad and the bass get no notes.

**The mixer.** One mixer, `mix`. The lead's signal is its first channel, the pad's its second and the bass's its third.

**What the person plays.** One modulation depth for the whole trio: a single depth Control, and all three voices follow it. The mixer's master level. And each voice's own cutoff, as above.

**Time.** The workbench runs on the display's frames. Say so in the file; do not leave it to a default.

**The page.** Two columns, the left three times as wide as the right.

- The left column holds the three voices' faces, top to bottom in the order lead, pad, bass, each the same height.
- The mixer's meter sits on top of the lead's face, in the face's top right corner, with each meter cell 20 of the face's panel units on a side. (The meter is 3 cells wide and 1 high; the face is 120 panel units wide and 80 high. In both, x grows to the right and y grows downward.)
- The right column shows one thing at a time, under tabs, in this order: the sequencer's roll, the mixer's strip, and the page's generated controls view.

Nothing else: no other part, no other wire, no view placed twice.

When `./check.sh` exits 0 and `REPORT.md` is written, you are done.
