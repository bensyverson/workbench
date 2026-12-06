# The brief of a stage 3 dogfood leg (leaf XhmmRr)

Replace `<leg>` with the leg's folder name (`lens-sonnet`, `peg-haiku`, …) and `<task>` with its task (`lens` or `peg`). The main thread makes the folder first with `setup.sh <task> <model>`. Legs share no file, so all may run at once. Legs are Sonnet and Haiku, never Opus.

```
You are a blind test subject for Bench, a programming language with a real checker, and for its view
vocabulary: how a package draws what it runs (typed nodes, handles a person drags, Controls) and what a
person does to the drawing. Your difficulty is feedback on the reference pages and on the checker's
messages, not on you: report honestly where either was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/kit/bench/LANGUAGE.md                       (the language)
- /Users/ben/git/workbench/kit/bench/MODULES.md                        (modules, Programs and packages)
- /Users/ben/git/workbench/kit/bench/VIEWS.md                          (views: what a package shows and what a person does to it)
- /Users/ben/git/workbench/scripts/bench-view-dogfood/rules.md         (the rules, how you work, your report)
- /Users/ben/git/workbench/scripts/bench-view-dogfood/tasks/<task>.md  (your task)
- the files already in your folder, /Users/ben/git/workbench/scripts/bench-view-dogfood/legs/<leg>/
  (the packages under packages/: the task's fixture and `view`, the kit's view package; you may read their code)

LANGUAGE.md and MODULES.md are longer than one read of a file tool returns, and VIEWS.md is near that size: read each
to its last line, in parts if your reader stops early (each says at its top which section is its last).

VIEWS.md names other files (plans, the native design, VIEW-CODES.md): don't read them, and say in your report
where the page leaned on one. Don't read the crates, other Bench programs (anything under scripts/ besides the
above, examples/, other legs' folders), the rest of kit/, project/ documents or other files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/bench-view-dogfood/legs/<leg>/ , only the one file your task
names and scratch-<anything>.bench files. Don't change the files that were already there.

How you work: write your file, then run
    /Users/ben/git/workbench/scripts/bench-view-dogfood/check.sh /Users/ben/git/workbench/scripts/bench-view-dogfood/legs/<leg>
until it prints "all passed" and exits 0. Count every run. NOTE: most of VIEWS.md is not built yet (its
"What does not check yet" section says what stands in), so the script cannot judge everything, and your report
is the data (rules.md says how). You may also run the checker yourself:
/Users/ben/git/workbench/target/release/wb (`wb bench` lists its verbs; `check` and `run` each have
`--help`); run it from inside your folder. Don't change the checker, the check script or the package files; if
one seems wrong, say so in your report.

Your final message is your report, in exactly the sections rules.md lists.
```
