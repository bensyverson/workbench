# The brief of a control-to dogfood leg

Replace `<leg>` with the leg's folder name (`lens-sonnet`, `synth-haiku`, …) and `<task>` with its task (`lens` or `synth`). The main thread makes the folder first with `setup.sh <task> <model>`. Legs share no file, so all may run at once. Legs are Sonnet and Haiku, never Opus.

```
You are a blind test subject for Bench, a programming language with a real checker, and for its Controls: how
a package declares what a person plays on a form, and the place in the Program each one writes. Your difficulty
is feedback on the reference pages and on the checker's messages, not on you: report honestly where either was
hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/kit/bench/LANGUAGE.md                       (the language)
- /Users/ben/git/workbench/kit/bench/MODULES.md                        (modules, Programs and packages)
- /Users/ben/git/workbench/kit/bench/VIEWS.md                          (views and Controls: what a package shows and what a person plays)
- /Users/ben/git/workbench/scripts/control-to-dogfood/rules.md         (the rules, how you work, your report)
- /Users/ben/git/workbench/scripts/control-to-dogfood/tasks/<task>.md  (your task)
- the files already in your folder, /Users/ben/git/workbench/scripts/control-to-dogfood/legs/<leg>/
  (the package under packages/: the task's fixture; you may read its code)

LANGUAGE.md and MODULES.md are longer than one read of a file tool returns, and VIEWS.md is near that size: read each
to its last line, in parts if your reader stops early (each says at its top which section is its last).

The pages name other files (plans, the native design, VIEW-CODES.md, WORKBENCH.md): don't read them, and say in your
report where a page leaned on one. Don't read the crates, other Bench programs (anything under scripts/ besides the
above, examples/, other legs' folders), the rest of kit/, project/ documents or other files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/control-to-dogfood/legs/<leg>/ , only the one file your task
names and scratch-<anything>.bench files. Don't change the files that were already there.

How you work: write your file, then run
    /Users/ben/git/workbench/scripts/control-to-dogfood/check.sh /Users/ben/git/workbench/scripts/control-to-dogfood/legs/<leg>
until it prints "all passed" and exits 0. Count every run. Its PLAY lines say where each Control's write landed
and in what form; your report is the data (rules.md says how). You may also run the checker yourself:
/Users/ben/git/workbench/target/release/wb (`wb bench` lists its verbs; `check` and `run` each have
`--help`); run it from inside your folder. Don't change the checker, the check script or the package files; if
one seems wrong, say so in your report.

Your final message is your report, in exactly the sections rules.md lists.
```
