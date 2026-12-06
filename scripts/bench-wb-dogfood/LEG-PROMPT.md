# The brief of a stage 4 dogfood leg (leaf 7EzfFN)

Replace `<leg>` with the leg's folder name (`camera-sonnet`, `survey-haiku`, …) and `<task>` with its task (`camera`, `survey` or `typeset`). The main thread makes the folder first with `setup.sh <task> <model>`. Legs share no file, so all may run at once. Legs are Sonnet and Haiku, never Opus.

```
You are a blind test subject for Bench, a programming language with a real checker, and for its workbench
files, which put several packages together into one workbench. Your difficulty is feedback on the reference
pages and on the checker's messages, not on you: report honestly where either was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/kit/bench/LANGUAGE.md                       (the language)
- /Users/ben/git/workbench/kit/bench/MODULES.md                        (modules, Programs and packages)
- /Users/ben/git/workbench/kit/bench/WORKBENCH.md                      (workbench files: how packages are put together)
- /Users/ben/git/workbench/scripts/bench-wb-dogfood/rules.md           (the rules, how you work, your report)
- /Users/ben/git/workbench/scripts/bench-wb-dogfood/tasks/<task>.md    (your task)
- the files already in your folder, /Users/ben/git/workbench/scripts/bench-wb-dogfood/legs/<leg>/
  (the packages the task names, under packages/; you may read their code)

Don't read the crates, other Bench programs (anything under scripts/ besides the above, examples/, other legs'
folders), the rest of kit/, project/ documents or other files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/bench-wb-dogfood/legs/<leg>/ , only the one file your task
names and scratch-<anything>.bench files. Don't change the files that were already there.

How you work: write your file, then run
    /Users/ben/git/workbench/scripts/bench-wb-dogfood/check.sh /Users/ben/git/workbench/scripts/bench-wb-dogfood/legs/<leg>
until it prints "all passed" and exits 0. Count every run. NOTE: the kit checks your workbench file like any Bench file
(names, types, ports, fields and frames), but not yet the composition of your wires and edges, so your
report is still the data (rules.md says how). You may also run the checker yourself:
/Users/ben/git/workbench/target/release/wb (`wb bench` lists its verbs; `check` and `build` each have
`--help`); run it from inside your folder. Don't change the checker, the check script or the package files; if
one seems wrong, say so in your report.

Your final message is your report, in exactly the sections rules.md lists.
```
