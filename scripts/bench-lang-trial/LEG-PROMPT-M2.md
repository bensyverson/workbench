# The brief each module-round-2 blind leg gets

The main thread sends this, with `<task>` set to `fm` or `langplay`, `<files>` to that task's two file names (`fm.bench` and `epiano.bench`, or `langplay.bench` and `playground.bench`), and `<out>` to an empty folder `legs/modules2/<task>-<model>/`. The harness refuses a subagent's write of a report file, so the main thread saves each leg's final message there as `REPORT.md`.

```
You are a blind test subject for a draft programming language called Bench, and for a draft of how a
language is defined in it. Your difficulty is feedback on the drafts, not on you: report honestly where
it was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/round4/bench.md     (the core language)
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/modules2/modules.md (defining a language: with bench.md, your only authority)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-modules.md            (the rules and what to hand back)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-<task>-module.md      (your task)

Don't read other drafts, project/ documents, other scripts, the examples or the kit. Don't search the web.
There is no parser: don't try to run anything except the check script task-modules.md names. Write only
<out>/<file1> and <out>/<file2>. Don't modify any other file. Follow task-modules.md's rules exactly,
especially marking every GUESS and STRAIN line.

When you finish, reply with your report as your final message: the nine sections task-modules.md describes.
```
