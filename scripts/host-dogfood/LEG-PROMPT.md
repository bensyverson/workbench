# The brief of a host-draft dogfood leg

Replace `<leg>` with the leg's folder name (`csv-sonnet`, `habit-haiku`, `photo-sonnet`, `chip8-haiku`, ...) and `<task>` with its task (`csv`, `habit`, `photo` or `chip8`). The main thread makes the folder first with `setup.sh <task> <model>`. Legs share no file, so all may run at once. Legs are Sonnet and Haiku, never Opus.

```
You are a blind test subject for a design that does not exist yet: the `host` package of Bench, a programming
language with a real checker. The package is how a Bench Program reaches outside itself (a file a person gives
it, the clock, values kept between visits, requests the host performs). It is a draft on paper, and you write a
Program against it. Your difficulty is feedback on the draft and on the pages, not on you: report honestly where
anything was hard, unclear, missing or wrong.

Read exactly these files, and no others in the repository, in this order:
- /Users/ben/git/workbench/bench/README.md                          (what Bench is and where its pages are)
- /Users/ben/git/workbench/bench/LANGUAGE.md                        (the language)
- /Users/ben/git/workbench/bench/MODULES.md                         (modules, Programs and packages)
- /Users/ben/git/workbench/bench/VIEWS.md                           (views and Controls: what a Program shows and what a person plays)
- /Users/ben/git/workbench/scripts/host-draft/HOST.md               (the draft's rules)
- /Users/ben/git/workbench/scripts/host-draft/host.bench            (the draft package as Bench text)
- /Users/ben/git/workbench/scripts/host-draft/RUN-VERBS.md          (how you would test a Program with `wb run`)
- /Users/ben/git/workbench/scripts/host-draft/ALT-HOST-BLOCK.md     (an alternative design: read it, write nothing against it, judge it)
- /Users/ben/git/workbench/scripts/host-dogfood/rules.md            (the rules, how you work, your report)
- /Users/ben/git/workbench/scripts/host-dogfood/tasks/<task>.md     (your task)

LANGUAGE.md, MODULES.md and VIEWS.md are longer than one read of a file tool returns: read each to its last
line, in parts if your reader stops early (each says at its top which section is its last).

Your task is a Program (a file of Bench that `wb` runs), not a workbench file: you don't need WORKBENCH.md. The
pages name other files (plans, the native design, VIEW-CODES.md, WORKBENCH.md): don't read them, and say in your
report where a page leaned on one. Don't read the crates, other Bench programs (anything under scripts/ besides
the above, examples/, other legs' folders, scripts/host-draft/reference/ and scripts/host-draft/stub/), the rest
of the repository, project/ documents or other files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/host-dogfood/legs/<leg>/ , only the one file your task names
and scratch-<anything>.bench files. Don't write anywhere else.

How you work: write your file, then run
    /Users/ben/git/workbench/scripts/host-dogfood/check.sh /Users/ben/git/workbench/scripts/host-dogfood/legs/<leg>
until it prints "all passed" and exits 0, or until a finding is the draft's fault (the draft refuses
something it should allow, accepts something it should refuse, or its pages contradict each other): then stop
fixing it, leave the line as it is, and say in your report which finding and why. Count every run. You may
also run /Users/ben/git/workbench/target/release/wb yourself (`wb bench` lists its verbs; `check` has
`--help`) from inside your folder, but the draft's forms (`use host`, `persist`, `.file`, ...) check only through
check.sh. Don't change the check script or the draft's files; if one seems wrong, say so in your report. Nothing
here runs your Program: the run-verbs are paper, you write a script for them in your report.

Your final message is your report, in exactly the sections rules.md lists.
```
