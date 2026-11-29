**Difficulty: 2 of 5.** All files are handed in and `./check.sh` reports no violations for the definitions and all six examples; every refusal listed in the report was proved with a one-mistake Program and then deleted.

The hardest part was naming a thing a package declares, such as `"lead.cutoff"`. That name has to resolve through the program to its package and then to that package's knobs, and the kit's `ref` only resolves one flat namespace. I wrote these as dotted strings checked by my own slot checks. That costs forward references: a program must be declared above any line that addresses it.

The same limit shows up one level higher: a Grammar cannot read what another package declares. So each client restates the package's views, knobs, inputs and outputs in a `.uses` line, and nothing in this folder checks that against the real package. Both are reported under Gaps rather than hidden.

Three things in the report you might not expect:

- **Placeholder texts:** every program `text` in the examples is invented, because the packages' languages are not described.
- **Client 5's "large" knob:** it is said only as the knob's share of the row; the language has no "large" look.
- **Extra section:** the R4 table of refused mistakes sits after the nine R6 sections, as a tenth.

Everything is in the task folder: `client.dialect.js`, `client.grammar.js`, `examples/1.js` to `examples/6.js`, and `REPORT.md`.
