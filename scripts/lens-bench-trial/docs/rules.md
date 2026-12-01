# Rules

**R1. Your folder.** Work only in the folder this test gave you. Read only its files: `task.md`, this file, `prescriptions/`, and the kit's documentation under `docs/` (start at `docs/kit/START.md`). A link in the documentation that points outside `docs/` is not there to read: if you needed it, say so under **Docs I could not reach**. Read a long document with your file-reading tool, a part at a time by offset, not with `cat`: `docs/kit/API.md` is over 40 KB.

**R2. Your hand-in.** One package folder in your folder, named by your Dialect's `name`, holding its `wb-package.json`, its Dialect, Grammar, runtime and UI modules, the module of each view's function, the JSON data file of the glass catalog, and the two prescribed examples in the manifest's `examples`; and `workbench.js` (the glue) beside it. Hash the package with `./hash.sh <folder>` after every change to its files (the data file included). `./check.sh` must exit 0.

**R3. Imports and reach.** A package's modules import only `"kit/define"` and the package's own files; a view's module imports nothing from outside the package. Nothing loads from the network and nothing uses a Node built-in: no `fetch`, no URL, no dynamic `import()`, no `node:` specifier. The glue imports only `"kit/workbench"` and your package by name.

**R4. No invented API.** Use only what the documentation says exists. When the kit cannot say something you need, do what it can, and list the need under **Gaps**: what you needed, and the smallest change that would let you say it.

**R5. REPORT.md**, in your folder, with these sections in this order:
1. **Difficulty**: 1 (easy) to 5 (could not finish), and one line on why.
2. **What I built**: a short description, and how a person uses it.
3. **Where the trace lives**: which of your files computes the trace, the EFL and the BFL, and the chart's numbers; where the glass catalog lives, how it reaches the runtime, and what reaches the views.
4. **The views**: how hard they were (1 to 5); what your functions compute and what they only draw; the chart you chose, and why; anything you put in a view that belongs in the run's state, with why; what the markup rules or the gesture attributes made awkward or impossible; and what `./check.sh` told you about a view that you would not have seen otherwise.
5. **The page**: how the docked layout in `workbench.js` was to write, and what you could not say about it.
6. **Where the docs misled me**: each place a document said something that turned out wrong or that you read wrongly, with the file and what happened.
7. **What I guessed**: each decision the documents did not settle for you.
8. **APIs I fought**: each part of the kit that made you rewrite something, and why.
9. **Gaps**: per R4. A chart the kit cannot draw, a file a view cannot read, a layout it cannot say: each belongs here if it cost you something.
10. **Docs I could not reach**: per R1.
11. **Checker runs**: how many times you ran `./check.sh`, and the codes it gave you along the way.

**R6. Done** means `./check.sh` exits 0 and `REPORT.md` is written. Don't polish past that.

**R7. The views are declared views drawn by pure functions.** Your UI declares the cross-section and the performance view as views and names the module whose function draws each. The function is pure: the same input gives the same markup, and it reads no clock and keeps nothing between calls. A view decides nothing: every number it draws comes from the run's state, an output or a value the view declares it reads, and every change a person makes is declared in the markup, as the documentation says. The chart's numbers are computed in the runtime, from the same trace as the cross-section, and kept in the state; the performance view maps them to an svg. If you had to compute something in a function that a test would want to ask for, say so under **The views**.

**R8. The catalog is data.** The glass catalog is one JSON file of your package, named in your Dialect and read by the runtime. A module holds no copy of the table. If a Grammar check or a view needed the table and could not read the file, say so under **Gaps**.
