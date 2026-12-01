# Rules

These bind you. A program checks what it can (`./check.sh`); a person reads the rest.

**R1. Read only what you are given.** Your folder: `task.md`, this file, `docs/` and the scripts. Open nothing else: not the repository the scripts point into, not the kit's source, not another folder. If a page of `docs/` is not enough, that is a finding: say so in `REPORT.md`. Do not read the kit's source to fill the gap.

**R2. Write only in your folder.** A package folder, `workbench.js` and `REPORT.md`. Never edit `docs/`, `check.sh`, `hash.sh`, `wb.sh`, `task.md` or this file. Delete scratch files you make, and keep them in your folder.

**R3. Imports.** A package's modules import `"kit/define"` and files of their own package, nothing else; `workbench.js` imports `"kit/workbench"` and your package by its folder's name, nothing else. No network, no Node built-in, no dependency, no `import()` expression. (`check.sh` fails the first two as T715.)

**R4. Do not invent API.** If the kit cannot say something, do not work around it silently and do not guess a spelling: express what you can, and report the gap (what you needed, and the smallest change that would let you say it).

**R5. `REPORT.md`** has these sections, each a heading with at least a sentence under it:

1. **What I built** (the files, and what each does).
2. **Where the algorithm lives** (how the graph of operators is written and checked, and what the edit that rewires it is).
3. **Where rendering happens, and how it fits a workbench with no clock** (what is state, what is not, which function renders, who calls it, and what you found out about `.clock("none")` and demand parts).
4. **Sine** (did you write `sin` in the kit's subset? how? if not, why not; the same for `exp` and `pow`).
5. **Live audio** (how it would be done on top of this: where the worklet lives, the clock, the note posting; what you would need from the kit).
6. **Where the documents misled me.**
7. **What I had to guess.**
8. **Kit gaps** (what you needed that the kit could not express, and the smallest change that would let you say it; "none" if none).
9. **Difficulty** (1 easy to 5 very hard, and the hardest part).

**R6. The gate.** Run `./check.sh` until it is clean, or until what remains is a rule you can show is wrong or a kit gap: name each in `REPORT.md`. Run `./hash.sh <package folder>` after every edit to a package file. Run it as often as you like: it logs each run.

**R7. Keep it small.** A file a reader can hold in their head: a few hundred lines. Comments say why, not what. American English.
