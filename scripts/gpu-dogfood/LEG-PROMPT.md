# The brief of a GPU dogfood leg (leaf R8nM9C)

The main thread makes the leg's folder first with `setup.sh <task> <model>`, which also writes this brief filled for the leg to `legs/<task>-<model>.prompt.md` (beside the folder, not in it): hand that file's text to the agent. `<leg>` is the folder's name (`texture-sonnet`, `lens-haiku`, `plot-sonnet`, …), `<task>` its task (`texture`, `lens` or `plot`) and `<file>` the one file it writes (`texture.bench`, `lens.bench` or `plot.bench`). Legs share no file, so all may run at once. Legs are Sonnet, with at least one Haiku, never Opus. This file holds exactly one fenced block: setup.sh fills and writes that block.

```
You are a blind test subject for Bench, a programming language with a real checker, and for a draft of how a
package draws a picture computed per pixel on the GPU: a `gpu` function (a function that must lower to a GPU),
shown by a `surface` node in a view, with a small package of shading helpers. The draft is partly built: the
rules file says what the tools refuse today only because it is not built yet. Your difficulty is feedback on
the draft pages, not on you: report honestly where they were hard, unclear or wrong.

Read exactly these files, and no others in the repository, each to its last line (they are longer than one read
of a file tool returns: read in parts if your reader stops early):
- /Users/ben/git/workbench/kit/bench/README.md                         (what Bench is; its codes)
- /Users/ben/git/workbench/kit/bench/LANGUAGE.md                       (the language)
- /Users/ben/git/workbench/kit/bench/MODULES.md                        (modules, Programs, packages; "GPU functions (draft)" is the subset and the `shade` package)
- /Users/ben/git/workbench/kit/bench/VIEWS.md                          (views; "A GPU surface (draft)" is the node)
- /Users/ben/git/workbench/scripts/gpu-dogfood/rules.md                (the rules, the known gaps, how you work, your report)
- /Users/ben/git/workbench/scripts/gpu-dogfood/tasks/<task>.md         (your task)
- the files already in your folder, /Users/ben/git/workbench/scripts/gpu-dogfood/legs/<leg>/
  (the packages under packages/: `shade`, and the task's fixture if it has one; you may read their code)

These pages name other files (plans, the native design, the backlog, VIEW-CODES.md): don't read them, and say
in your report where a page leaned on one. Don't read the crates, other Bench programs (anything under
scripts/ besides the above, examples/, other legs' folders), the rest of kit/, project/ documents or other
files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/gpu-dogfood/legs/<leg>/ , only the one file your task names
(<file>) and scratch-<anything>.bench files. Don't change the files that were already there.

How you work: write <file>, then run
    /Users/ben/git/workbench/scripts/gpu-dogfood/check.sh /Users/ben/git/workbench/scripts/gpu-dogfood/legs/<leg>
until it prints "all passed" and exits 0. Count every run. The script runs the checker and `wb gpu` on your
file, sorts what they say into KNOWN GAP (not built yet: not your error) and REAL (yours to fix), and checks
that the picture is not one flat color and that your file holds what the task asks. You may also run the tools
yourself, from inside your folder: /Users/ben/git/workbench/target/release/wb (`wb bench check <file>`,
`wb gpu <file> --grid <n>`; `wb gpu --help` lists its options). Don't change the checker, the check script or
the package files; if one seems wrong, say so in your report.

Your final message is your report, in exactly the sections rules.md lists.
```
