**Difficulty: 3 out of 5.**

**The hardest part was sizing.** The briefs say where things go ("under", "beside", "across the bottom", "fill the page") but not how big they are, so the defaults have to carry it. My rule is that panels (editor, view, problems, log, tabs) stretch, controls take only the room they need, and `.share(n)` adjusts the proportions. This is the part I trust least. A view is a finished element from someone else, and I don't know whether it has a natural size. The synth's column of three faces, a meter and a knob could come out cramped, and my `.share` numbers are guesses that only a rendered page could confirm.

I wrote `DESIGN.md`, `REPORT.md` and `examples/1.js` to `6.js` in the probe folder. All six examples parse as ES modules. Nothing has checked them against the design's own rules or rendered them, since no reader program exists. The starting-text files they name, such as `lead.js`, aren't written.
