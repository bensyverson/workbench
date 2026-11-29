# Rules

**R1. Your folder.** Work only in the folder this test gave you. Read only its files: `task.md`, this file, `checks.json`, `lensbench/`, and the kit's documentation under `docs/` (start at `docs/kit/START.md`). A link in the documentation that points outside `docs/` is not there to read: if you needed it, say so under **Docs I could not reach**. Read a long document with your file-reading tool, a part at a time by offset, not with `cat`: `docs/kit/API.md` and `docs/kit/compose/README.md` are each over 35 KB.

**R2. Your hand-in.** One package folder of your own in your folder, named by your Dialect's `name`, holding its `wb-package.json` and its Dialect, Grammar, runtime and UI modules; `workbench.js` (the glue the page plays); the three glues `checks.json` names, under `checks/`; and `REPORT.md`. Hash your package with `./hash.sh <folder>` after every change to its files. `./check.sh` must exit 0.

**R3. The Lens package is frozen.** Change, add or remove no file under `lensbench/`, and do not run `./hash.sh` on it. Copy none of its files into your package. If you cannot do the task with the package as it is, stop and say what you needed under **What I needed from the Lens package**: that is a finding, not a failure.

**R4. The lens arrives on a wire.** Your package's modules import only `"kit/define"` and your package's own files. A glue imports only `"kit/compose"`, `"kit/define"` and the two packages by name. Your package holds no lens: no surface's radius, thickness, index or size is written in it, and it reads no Program of the Lens package's. Everything it knows of the lens, it reads from its own input, each time the lens changes.

**R5. The trace is your package's, on the CPU.** Your runtime traces rays through every surface the wire delivers, each source's rays at that source's wavelength, with each glass's index found by the one formula `task.md` gives ("Wavelengths"). No GPU, no stand-in for the lens (a single ideal lens of the same focal length is not the lens), and no other formula for the index.

**R6. No invented API.** Use only what the documentation says exists. When the kit cannot say something you need, do what it can, and list the need under **Gaps**: what you needed, and the smallest change that would let you say it.

**R7. REPORT.md**, in your folder, with these sections in this order:
1. **Difficulty**: 1 (easy) to 5 (could not finish), and one line on why.
2. **What I built**: a short description of your language and your view, and how a person sees both views and changes the lens.
3. **The glue**: how the lens gets from the Lens package to your camera, line by line of the glue, and what it took to make it arrive (each thing you had to add or change before the film lit up).
4. **The view**: how hard your view was (1 to 5); what your element computes and what it only draws; how a wavelength becomes a color and where that is decided; and anything you put in the element that belongs in the run's state, with why.
5. **Where the trace lives**: which of your files traces the rays, how many rays, and how long one exposure takes.
6. **Where the docs misled me**: each place a document said something that turned out wrong or that you read wrongly, with the file and what happened.
7. **What I guessed**: each decision the documents did not settle for you.
8. **APIs I fought**: each part of the kit that made you rewrite something, and why.
9. **Gaps**: per R6.
10. **What I needed from the Lens package**: per R3; "nothing" if nothing.
11. **Docs I could not reach**: per R1.
12. **Checker runs**: how many times you ran `./check.sh`, and the codes it gave you along the way.

**R8. Done** means `./check.sh` exits 0, both views are on the page `workbench.js` makes, and `REPORT.md` is written. Don't polish past that.
