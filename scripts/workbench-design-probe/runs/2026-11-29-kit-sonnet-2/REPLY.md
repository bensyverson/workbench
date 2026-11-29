**Difficulty: 2 out of 5.** All six clients are written as Programs and `./check.sh` reports no violations.

**The hardest part** was that a Grammar has no way to learn what a package declares. Refusing a wrong port, knob or view name meant writing the four packages' declarations into a table in `client.grammar.js`. That means the language only knows `plot`, `voice`, `keys` and `mixer`, and a new package needs the Grammar edited. I report this as the main gap in `REPORT.md`, with the change I'd suggest: let the host pass a catalog of package manifests that checks can read. The other weak spot is that a misspelled screen element gets only the kit's generic message, which cuts off the list of valid forms and doesn't say what to write.

Two limits on what was verified:
- **Program texts:** the texts in clients 4, 5 and 6 are placeholders, since no package exists to define or check their languages.
- **Refusals:** I tested most of them with one-mistake Programs and then deleted those files. The ones I didn't try are marked "not tried" in the report.
