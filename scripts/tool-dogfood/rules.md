# The rules

`task.md` says what to hand in. Everything goes in your folder.

## The rules

- **R1. Only what the pages say.** Every key, helper and call is one a page under `docs/` names; what a package you were given offers is what its `README.md` and `wb show` say. Don't invent API. Don't read the kit's source (`<DIR>.kit`, which the pages call `<kit>`): run its tools. A link in a page that leads to a file you were not given is not yours to follow: if you needed it, say so in your report.
- **R2. Don't change the packages you were given.** In `workbench.js`, keep what is there and add what you need.
- **R3. Imports.** A workbench file imports `kit/workbench` and packages, each by its folder's name. A package imports `kit/define` and its own files.
- **R4. Handles.** Whatever a handle can name is named by its handle, not by text.
- **R5. How you write it is yours to choose.** Judge by what a person and a small AI model would write correctly and read easily. No way is the expected one: if the obvious way in the pages was worse here and you did it another way, that is a useful answer; say so.
- **R6. Check your work.** `./check.sh` loads your studio and your package with the kit's own tools, and prints what they say and how your view's sample states look. You may run those tools yourself too (`wb`, as the pages describe it, is `<DIR>.kit/scripts/wb/wb.js`). A clean check does not show that your files do what the task says: that is yours to judge.
- **R7. The report.** `REPORT.md` has the headings `task.md` lists, each as written there, in order. Under "Where the pages made me guess", also quote each message from a tool that misled you or did not say what to write.
