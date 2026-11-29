**Difficulty: 4**

The hardest part was saying behaviour without functions, and knowing where to stop. A page needs a few things that feel like code: what a button does, what shows when the run breaks, one knob driving three voices. Each was easy on its own as a plain value made by a call: `resetText(student)`, `when(isBroken(), …)`, `link('depth', …)`. But each one points at a next step. A condition on problems invites a condition on an output, then comparison, then arithmetic, and the description becomes a program held in call trees. I drew the line at "the page may test the run's state and whether a text has problems, but may not look at values", and wrote example 6 to see whether a real client fits under it. It does, but the first thing it cannot say, "show 'You win' once the score passes 100", is something a person would ask for in the first week. The second hard thing was layout sizing: one rule (small parts take their natural size, big parts share the rest, `.share(n)` adjusts) is the least I could find. It is the part of the reference page I would test first on a small model.

The six examples parse as ES modules under `node --check`; nothing else was run, since there is no reader to run them against.

Files are in the working folder:
- `DESIGN.md`
- `REPORT.md`
- `examples/1.js`
- `examples/2.js`
- `examples/3.js`
- `examples/4.js`
- `examples/5.js`
- `examples/6.js`
