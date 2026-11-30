# The rules

`task.md` says what to hand in. Everything goes in your folder's top level.

## The rules

- **R1. Only what the pages say.** Every key, helper and call is one a page under `docs/` or `draft-api.md` names. Don't invent API. A link in a page that leads to a file you were not given is not yours to follow: if you needed it, say so in your report.
- **R2. `draft-api.md` is newer than `docs/`.** Where a page under `docs/` speaks of a composing file or a glue (`kit/compose`, `compose()` and its calls), `draft-api.md` replaces it. Everything else in `docs/` holds, including what it says a wire's options and an edge mean.
- **R3. Imports.** A workbench file imports `kit/workbench` and the packages it is given, each by its name. A package imports `kit/define` and its own files.
- **R4. Handles.** Whatever a handle can name is named by its handle, not by text.
- **R5. How you write it is yours to choose.** Judge by what a person and a small AI model would write correctly and read easily. No way is the expected one: if the obvious way in the pages was worse here and you did it another way, that is a useful answer; say so.
- **R6. Nothing can be run.** `kit/workbench` is not built. `./check.sh` only reads your files and reports what these rules and `draft-api.md` forbid; a clean check does not mean your files are right. Check them against the pages by reading. Where a page does not settle something, decide, and say so in your report.
- **R7. The report.** `REPORT.md` has the headings `task.md` lists, each as written there, in order.
