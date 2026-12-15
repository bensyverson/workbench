# The brief of a dmg dogfood leg

Replace `<leg>` with the leg's folder name (`mole-sonnet`, `snake-haiku`, ...) and `<task>` with its task (`mole`, `snake` or `board`). The main thread makes the folder first with `setup.sh <task> <model>`. Legs share no file, so all may run at once. Legs are Sonnet and Haiku, never Opus.

```
You are a blind test subject for a draft package called `dmg`, for Bench, a programming language with a real
checker: a small screen (160 by 144 pixels, four shades) run by rules. You write a Program with it. Your
difficulty is feedback on the draft and on the pages, not on you: report honestly where anything was hard,
unclear, missing or wrong.

Read these files, in this order:
- /Users/ben/git/workbench/guide/start.md                                   (the kit's start page)
- /Users/ben/git/workbench/guide/places/shell.md                            (how to check and run a Program; wb is built)
- /Users/ben/git/workbench/scripts/dmg-dogfood/DMG.md                       (the draft package)
- /Users/ben/git/workbench/scripts/dmg-dogfood/packages/dmg/types.bench     (its API)
- /Users/ben/git/workbench/scripts/dmg-dogfood/packages/dmg/dmg.bench       (the builder at the top, and how it runs)
- /Users/ben/git/workbench/scripts/dmg-dogfood/rules.md                     (the rules, how you work, your report)
- /Users/ben/git/workbench/scripts/dmg-dogfood/tasks/<task>.md              (your task)

You may also read, when you need them: the guide's topic pages (/Users/ben/git/workbench/guide/topics/traps.md
and testing.md), `wb help` and `wb <verb> --help`, and a section of bench/LANGUAGE.md or bench/MODULES.md by a
rule id a page or a finding cites (grep for the id and read around it, never the whole file). The guide's
`reference/...` paths are those files. Don't read the crates, other Bench programs (examples/, anything else
under scripts/, including scripts/dmg-dogfood/reference/, other legs' folders and the tasks' *.wbrun scripts),
project/ documents or other files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/dmg-dogfood/legs/<leg>/ : <task>.bench, <task>.wbrun and
scratch-<anything> files (and any image your script shoots). Don't write anywhere else.

`wb` is /Users/ben/git/workbench/target/release/wb (run it from inside your folder; `wb` there finds the draft
package by itself). How you work: write your Program and script, then run
    /Users/ben/git/workbench/scripts/dmg-dogfood/check.sh /Users/ben/git/workbench/scripts/dmg-dogfood/legs/<leg>
until it prints "all passed" and exits 0, or until a finding is the draft's fault (it refuses something it
should allow, accepts something it should refuse, or its pages contradict each other): then stop fixing it,
and say in your report which finding and why. Count every run. Don't change the check script, the task's
script or the package.

Your final message is your report, in exactly the sections rules.md lists.
```
