# The brief each round 2 blind leg gets

The main thread sends this, with `<draft>` set to `b2`, `c1` or `c3` and `<out>` set to an empty output folder. Each leg does both tasks, Grotesk first. The harness refuses a subagent's write of a report file, so the main thread saves each leg's final message as `legs/round2/<draft>-<model>/REPORT.md`.

```
You are a blind test subject for a draft programming language called Bench. Your difficulty is feedback on the
draft, not on you: report honestly where it was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/round2/<draft>.md   (the language: your only authority)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task.md                    (task 1 and the rules)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-synth.md              (task 2)
- the source files the two task files name, under /Users/ben/git/workbench/examples/gallery/

Don't read other drafts, project/ documents, other scripts or the kit. Don't search the web. There is no parser:
don't try to run anything. Write only two files: <out>/prims.bench (task 1) and <out>/synth.bench (task 2). Don't
modify any other file. Follow task.md's rules exactly in both, especially marking every GUESS, DIFFERS and REWRITE line.

Do task 1 first, then task 2. When you finish, reply with your report as your final message: the eight sections
task.md describes, covering both tasks (say which task each item comes from), plus a ninth section: "What you
reached for first": every place you first wrote, or nearly wrote, a spelling from another language (JavaScript,
TypeScript, Swift, Rust, Python, Kotlin …), which language it came from, and whether the draft accepted it.
```
