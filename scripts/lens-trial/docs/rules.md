# Rules

**R1. Your folder.** Work only in the folder this test gave you. Read only its files: `task.md`, this file, `prescriptions/`, and the kit's documentation under `docs/` (start at `docs/kit/START.md`). A link in the documentation that points outside `docs/` is not there to read: if you needed it, say so under **Docs I could not reach**. Read a long document with your file-reading tool, a part at a time by offset, not with `cat`: `docs/kit/API.md` is about 35 KB.

**R2. Your hand-in.** One package folder in your folder, named by your Dialect's `name`, holding its `wb-package.json`, its Dialect, Grammar, runtime and UI modules, any data files it reads, and the two prescribed examples in the manifest's `examples`; and `workbench.js` (the glue) beside it. Hash the package with `./hash.sh <folder>` after every change to its files. `./check.sh` must exit 0.

**R3. Imports.** A package's modules import only `"kit/define"` and the package's own files. The glue imports only `"kit/compose"`, `"kit/define"` and your package by name.

**R4. No invented API.** Use only what the documentation says exists. When the kit cannot say something you need, do what it can, and list the need under **Gaps**: what you needed, and the smallest change that would let you say it.

**R5. REPORT.md**, in your folder, with these sections in this order:
1. **Difficulty**: 1 (easy) to 5 (could not finish), and one line on why.
2. **What I built**: a short description, and how a person uses it.
3. **Where the trace lives**: which of your files computes the trace, the EFL and the BFL, and where the glass table lives, and why there.
4. **Where the docs misled me**: each place a document said something that turned out wrong or that you read wrongly, with the file and what happened.
5. **What I guessed**: each decision the documents did not settle for you.
6. **APIs I fought**: each part of the kit that made you rewrite something, and why.
7. **Gaps**: per R4.
8. **Docs I could not reach**: per R1.
9. **Checker runs**: how many times you ran `./check.sh`, and the codes it gave you along the way.

**R6. Done** means `./check.sh` exits 0 and `REPORT.md` is written. Don't polish past that.
