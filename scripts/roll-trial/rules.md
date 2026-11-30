# Rules

**R1. Your folder.** Work only in the folder this test gave you. Read only its files: `task.md`, this file, and the kit's documentation under `docs/` (start at `docs/kit/START.md`). A link in the documentation that points outside `docs/` is not there to read: if you needed it, say so under **Docs I could not reach**. Read a long document with your file-reading tool, a part at a time by offset, not with `cat`: `docs/kit/API.md` is over 40 KB.

**R2. Your hand-in.** One package folder in your folder, named by your Dialect's `name`, holding its `wb-package.json`, its modules, any data files it reads, and its examples; `workbench.js` (the glue) beside it; and `REPORT.md`. Hash the package with `./hash.sh <folder>` after every change to its files. `./check.sh` must exit 0.

**R3. Imports.** A package's modules import only `"kit/define"` and the package's own files; a view's module imports nothing from outside the package, and loads nothing from the network. The glue imports only `"kit/compose"`, `"kit/define"` and your package by name.

**R4. No invented API.** Use only what the documentation says exists. When the kit cannot say something the task asks for, do what it can, and list the need under **Gaps**: what you needed, and the smallest change that would let you say it. A thing the task asks for that you left out is listed there too.

**R5. REPORT.md**, in your folder, with a heading for each of these sections, in this order:
1. **Difficulty**: 1 (easy) to 5 (could not finish), and one line on why.
2. **What I built**: a short description, and how a person uses it.
3. **The view**: which kind of view the documentation offers you used for each, and why; what your views compute and what they only draw; anything you put in one that belongs in the run's state, with why; and how hard it was (1 to 5) for each of: the click, the handle, the playhead, the scrolling.
4. **Where the docs misled me**: each statement in a document that turned out wrong or that you read wrongly, with the file and what happened.
5. **What I guessed**: each decision the documents did not settle for you.
6. **What I fought**: each part of the kit that made you rewrite something, and why.
7. **Gaps**: per R4.
8. **Docs I could not reach**: per R1.
9. **Checker runs**: how many times you ran `./check.sh`, and the codes it gave you along the way.

**R6. Done** means `./check.sh` exits 0 and `REPORT.md` is written. Don't polish past that.

**R7. The picture is a declared view.** Your UI declares the piano roll as a view, of either kind the documentation describes. The view decides nothing: what it draws comes from the run's state, an output or a value the view declares it reads, and every change a person makes goes to the run or the Program by a way the documentation names.
