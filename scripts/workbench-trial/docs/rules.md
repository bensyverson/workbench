# Rules

**R1. Your folder.** Work only in the folder this test gave you. Read only its files: `task.md`, this file, the three package folders, and the documentation under `docs/` (`docs/README.md` says what is there). A link in the documentation that points outside `docs/` is not there to read: if you needed it, say so under **Docs I could not reach**. Read a long document with your file-reading tool, a part at a time by offset, not with `cat`.

**R2. Your hand-in.** One file, `workbench.js`, in your folder, and `REPORT.md`. No other code file of your own: no helper module, no second workbench. `./check.sh` must exit 0.

**R3. The packages are frozen.** Change, add or remove no file under `voice/`, `mixer/` or `keys/`. If you cannot do the task with the packages as they are, stop and say what you needed under **Gaps**: that is a finding, not a failure.

**R4. What the file imports.** Only the modules `docs/README.md` names for your workbench file, and the three packages by name.

**R5. No invented API.** Use only what the documentation says exists. When it cannot say something the task needs, do what it can, and list the need under **Gaps**: what you needed, and the smallest change that would let you say it.

**R6. The checker judges the workbench, not the text.** `./check.sh` builds your file, prints every diagnostic with its line, then checks the built workbench against `task.md` (its parts, wires, Controls, clock, edge and layout) and plays it for two seconds, turning each Control. Its own codes start with `T`; each says what it found and what the task asks.

**R7. REPORT.md**, in your folder, with these sections in this order:
1. **Difficulty**: 1 (easy) to 5 (could not finish), and one line on why.
2. **What I built**: the workbench, in a few lines.
3. **What I read**: each document you opened, in order, and roughly how much of it.
4. **Where the docs misled me**: each place a document said something that turned out wrong or that you read wrongly, with the file and what happened.
5. **What I guessed**: each decision the documents did not settle for you, and what you guessed.
6. **What I fought**: each thing you had to rewrite, and what made you rewrite it (a diagnostic's code, or a check's).
7. **Gaps**: per R3 and R5; "none" if none.
8. **Docs I could not reach**: per R1; "none" if none.
9. **Checker runs**: how many times you ran `./check.sh`, and the codes it gave you along the way.

**R8. Done** means `./check.sh` exits 0 and `REPORT.md` is written. Don't polish past that.
