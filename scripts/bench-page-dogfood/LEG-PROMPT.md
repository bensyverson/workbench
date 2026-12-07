# The brief of a page dogfood leg (leaf vPgkcr)

The main thread makes the leg's folder first with `setup.sh <task> <model>`, which also writes this brief filled for the leg to `legs/<task>-<model>.prompt.md` (beside the folder, not in it): hand that file's text to the agent. `<leg>` is the folder's name (`lens-sonnet`, `peg-haiku`, `fm-sonnet`, …), `<task>` its task (`lens`, `peg` or `fm`) and `<file>` the one file it writes (`lens.bench`, `peg.bench` or `fm.bench`). Legs share no file, so all may run at once. Legs are Sonnet and Haiku, never Opus. This file holds exactly one fenced block: setup.sh fills and writes that block.

```
You are a blind test subject for Bench, a programming language with a real checker, and for two drafts of
how a package reaches outside its run: an ACTION (a button that makes a file or an edit to the Program's text
from the run as it stands) and AUDIO OUT (a part that fills blocks of samples a page plays). Both are drafts:
the checker does not parse them yet (the rules file says which refusals are expected). Your difficulty is
feedback on the draft pages, not on you: report honestly where they were hard, unclear or wrong.

Read exactly these files, and no others in the repository, each to its last line (they are longer than one read
of a file tool returns: read in parts if your reader stops early):
- /Users/ben/git/workbench/kit/bench/README.md                         (what Bench is; its codes)
- /Users/ben/git/workbench/kit/bench/LANGUAGE.md                       (the language)
- /Users/ben/git/workbench/kit/bench/MODULES.md                        (modules, Programs, packages; "Audio out (draft)" is the audio spec)
- /Users/ben/git/workbench/kit/bench/VIEWS.md                          (views; "Actions (draft)" is the actions spec)
- /Users/ben/git/workbench/kit/bench/WORKBENCH.md                      (workbench files; `[wb.audio]` is the audio clock of a workbench)
- /Users/ben/git/workbench/scripts/bench-page-dogfood/rules.md         (the rules, how you work, your report)
- /Users/ben/git/workbench/scripts/bench-page-dogfood/tasks/<task>.md  (your task)
- the files already in your folder, /Users/ben/git/workbench/scripts/bench-page-dogfood/legs/<leg>/
  (the task's fixture package under packages/, if it has one; you may read its code)

These pages name other files (plans, native design notes, the audio spike, the backlog, VIEW-CODES.md): don't
read them, and say in your report where a page leaned on one. Don't read the crates, other Bench programs
(anything under scripts/ besides the above, examples/, other legs' folders), the rest of kit/, project/
documents or other files. Don't search the web.

Write only in /Users/ben/git/workbench/scripts/bench-page-dogfood/legs/<leg>/ , only the one file your task
names (<file>) and scratch-<anything>.bench files. Don't change the files that were already there.

How you work: write <file>, then run
    /Users/ben/git/workbench/scripts/bench-page-dogfood/check.sh /Users/ben/git/workbench/scripts/bench-page-dogfood/legs/<leg>
until it prints "all passed" and exits 0. Count every run. The script runs the checker on your file and sorts
what it says into EXPECTED (an entry or type of the drafts that is not built: not your error), PROBABLE
FALLOUT (a line that uses one of those, so the finding may follow from it) and REAL (yours to fix), and
checks that your file holds what the task asks. It cannot run an action or a step that does not parse, so your
report is the data (rules.md says how). You may also run the checker yourself, from inside your folder:
/Users/ben/git/workbench/target/release/wb (`wb bench` lists its verbs; `check` and `run` each have `--help`).
Don't change the checker, the check script or the fixture's files; if one seems wrong, say so in your report.

Your final message is your report, in exactly the sections rules.md lists.
```
