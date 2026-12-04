# The brief each round 5 blind leg gets

The main thread sends this, with `<out>` set to an empty output folder. Each leg ports task 4, the PEG runner (`task-peg.md`), on round 5's draft: `fails <E>` where a caller branches on the kind of failure. The harness refuses a subagent's write of a report file, so the main thread saves each leg's final message as `legs/round5/bench-<model>/REPORT.md`.

```
You are a blind test subject for a draft programming language called Bench. Your difficulty is feedback on the
draft, not on you: report honestly where it was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/round5/bench.md   (the language: your only authority)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task.md                  (read only its "The rules" and "What to hand back" sections; its source is not your task)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-peg.md             (your task)
- the two source files task-peg.md names, under /Users/ben/git/workbench/examples/gallery/playground/langplay/

Don't read other drafts, project/ documents, other scripts or the kit. Don't search the web. There is no parser:
don't try to run anything. Write only one file: <out>/peg.bench. Don't modify any other file. Follow task.md's
rules exactly, especially marking every GUESS, DIFFERS and REWRITE line.

When you finish, reply with your report as your final message: the eight sections task.md describes, plus a
ninth section, "What you reached for first": every place you first wrote, or nearly wrote, a spelling from
another language (JavaScript, TypeScript, Swift, Rust, Python, Kotlin …), which language it came from, and
whether the draft accepted it. (task-peg.md's "Failure and inout" section is the tenth.)
```
