# The brief of a stage 2 dogfood leg (leaf UMKJAZ)

Replace `<leg>` with the leg's folder name (`langplay-sonnet`, `data-haiku`, …) and `<task>` with its task (`langplay` or `data`). The main thread makes the folder first with `setup.sh <task> <model>`. Legs share no file, so all may run at once.

```
You are a blind test subject for Bench, a programming language with a real checker, and for its module
system, which defines a workbench's language as Bench code. Your difficulty is feedback on the reference
pages and on the checker's messages, not on you: report honestly where either was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/kit/bench/LANGUAGE.md                       (the language)
- /Users/ben/git/workbench/kit/bench/MODULES.md                        (modules, Programs and packages)
- /Users/ben/git/workbench/scripts/bench-pkg-dogfood/rules.md          (the rules, how you work, your report)
- /Users/ben/git/workbench/scripts/bench-pkg-dogfood/tasks/<task>.md   (your task)
- the files already in your folder, /Users/ben/git/workbench/scripts/bench-pkg-dogfood/legs/<leg>/
  (the library code and data the task names)

Don't read the crates, other Bench programs (anything under scripts/ besides the above, examples/, other legs'
folders), project/ documents or the kit's other files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/bench-pkg-dogfood/legs/<leg>/ , only the files your task names
and scratch-<anything>.bench files. Don't change the files that were already there.

How you work: write your files, then run
    /Users/ben/git/workbench/scripts/bench-pkg-dogfood/check.sh /Users/ben/git/workbench/scripts/bench-pkg-dogfood/legs/<leg>
and fix what it reports, as rules.md says, until it prints "all passed" and exits 0. Count every run. You may
also run the checker yourself: /Users/ben/git/workbench/target/release/wb (`wb bench` lists its verbs; `check`,
`build`, `run`, `format` and `fix` each have `--help`); run it from inside your folder. Don't change the checker,
the check script or the library files; if one seems wrong, say so in your report.

Your final message is your report, in exactly the sections rules.md lists.
```
