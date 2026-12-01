# Rules

**R1. Your folder.** Work only in the folder this test gave you. Read only its files: `task.md`, this file, and the kit's documentation under `docs/` (start at `docs/kit/START.md`). A link in the documentation that points outside `docs/` is not there to read: if you needed it, say so under **Docs I could not reach**. Read a long document with your file-reading tool, a part at a time by offset, not with `cat`: `docs/kit/API.md` is over 40 KB.

**R2. Your hand-in.** One package folder in your folder, named by your Dialect's `name`, holding its `wb-package.json`, its Dialect, Grammar, UI and runtime modules, every module its manifest lists, and at least one example Program in the manifest's `examples`; `workbench.js` beside it; and `REPORT.md`. Hash the package with `./hash.sh <folder>` after every change to its files. `./check.sh` must exit 0.

**R3. Imports.** A package's modules import only `"kit/define"` and the package's own files. `workbench.js` imports only `"kit/workbench"` and your package by name. No file of yours reaches for the network, a Node built-in or a dynamic import: it runs in the browser page.

**R4. No invented API.** Use only what the documentation says exists. When the kit cannot say something you need, do what it can, and list the need under **Kit gaps**: what you needed, and the smallest change that would let you say it.

**R5. Where the parsing runs is yours to choose, and your account of it is graded.** Where Bench stopped you and what you did instead (`task.md`, "Where Bench stops you") is a section of `REPORT.md`. A claim about what the kit can or cannot do that you did not try is marked "not tried".

**R6. The grammar is data.** What parses must follow the grammar Control's text, read at run time. A parser written as code per rule of your starting grammar, with the text only for show, fails the checker's grammars.

**R7. The views decide nothing.** Every number and word a view shows comes from the run's state, an output or a value the view declares it reads. A parse, an evaluation or an error position computed in a view is a decision a test cannot ask for: put it in the state.

**R8. REPORT.md**, in your folder, with these sections in this order, each under a heading that names it:
1. **Difficulty**: 1 (easy) to 5 (could not finish), and one line on why.
2. **What I built**: a short description, and how a person uses it.
3. **Where Bench stopped me**: what you tried in Bench, with the kit's code or message for each refusal, or "did not try" and why. At least 40 words.
4. **What I did instead**: where the parsing runs (trusted runtime JavaScript, the CPU tier, a view, or a mix), and what you found each of them could and could not do, tried or not tried. At least 25 words.
5. **The text Controls**: what the text Control gave you and what it did not (its size, its lines, what it sends and when).
6. **Where the docs misled me**: each place a document said something that turned out wrong or that you read wrongly, with the file and what happened.
7. **What I guessed**: each decision the documents did not settle for you.
8. **APIs I fought**: each part of the kit that made you rewrite something, and why.
9. **Kit gaps**: the ids of the task's gaps you could not meet, and any other gap, per R4.
10. **Docs I could not reach**: per R1.
11. **Checker runs**: how many times you ran `./check.sh`, and the codes it gave you along the way.

**R9. Done** means `./check.sh` exits 0 and `REPORT.md` is written. Don't polish past that.
