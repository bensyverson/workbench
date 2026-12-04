# The briefs for the combined run: core round 7 and modules round 5 (the rerun)

One blind run with four legs, Sonnet and Haiku on each of two tasks, so the core draft and the module reference get feedback from the same run (session 44, rerun of R6M4 on the revised drafts):

- **Core** (`drafts/round7/bench.md`): task 5, Lens Bench's ray tracer (`task-optics.md`). Output `legs/round7/optics-<model>/optics.bench`.
- **Modules** (`drafts/modules5/modules.md` over round 6's core): the data workbench, a language whose Programs decide their columns' types (`task-data-module.md`). Output `legs/modules5/data-<model>/data.bench` and `sales.bench`.

The harness refuses a subagent's write of a report file, so the main thread saves each leg's final message as `REPORT.md` in its folder.

## The optics legs

```
You are a blind test subject for a draft programming language called Bench. Your difficulty is feedback on the
draft, not on you: report honestly where it was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/round7/bench.md   (the language: your only authority)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task.md                  (read only its "The rules" and "What to hand back" sections; its source is not your task)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-optics.md          (your task)
- the three source files task-optics.md names, under /Users/ben/git/workbench/examples/gallery/lens-bench/lensbench/optics/

Don't read other drafts, project/ documents, other scripts or the kit. Don't search the web. There is no parser:
don't try to run anything. Write only one file: <out>/optics.bench. Don't modify any other file. Follow task.md's
rules exactly, especially marking every GUESS, DIFFERS and REWRITE line.

When you finish, reply with your report as your final message: the eight sections task.md describes, plus a
ninth section, "What you reached for first": every place you first wrote, or nearly wrote, a spelling from
another language (JavaScript, TypeScript, Swift, Rust, Python, Kotlin …), which language it came from, and
whether the draft accepted it. (task-optics.md's "Numbers and vectors" section is the tenth.)
```

## The data legs

```
You are a blind test subject for a draft programming language called Bench, and for a draft of how a
language is defined in it. Your difficulty is feedback on the drafts, not on you: report honestly where
it was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/round7/bench.md     (the core language)
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/modules5/modules.md (defining a language: with bench.md, your only authority)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-modules.md            (the rules and what to hand back)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-data-module.md        (your task)

Don't read other drafts, project/ documents, other scripts, the examples or the kit. Don't search the web.
There is no parser: don't try to run anything except the check script task-modules.md names. Write only
<out>/data.bench and <out>/sales.bench. Don't modify any other file. Follow task-modules.md's rules exactly,
especially marking every GUESS and STRAIN line.

When you finish, reply with your report as your final message: the nine sections task-modules.md describes,
plus a tenth, "Types the Program decides": how names that carry a type, the map whose values take their
key's type, and generic functions felt for columns, and where they fell short.
```
