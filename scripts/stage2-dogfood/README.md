# Stage 2 dogfood: Programs and handles as argument values, on paper

The paper dogfood of [the stage 2 draft](../../project/2026-11-29-programs-and-handles-as-values-draft.md) (leaf `hovFva`, criterion `blX`). A blind `claude -p` agent gets the kit's documentation as it is, both drafts' API sections (the recursive shape, then `program()`, `handle()`, `ctx.programs` and the call form of a nested value), a task and rules, and writes a Dialect, a Grammar and three Programs it cannot run. Nothing is built, so there is no checker: the hand-ins are read by hand.

The questions: does a leg take another language's Program and its ports as `program()` and `handle()`, or fall back to names in text; what does its check need from a held Program; and, with the call form now designed, does it spell a nested value as a literal or as calls?

```
scripts/stage2-dogfood/run.sh <fresh absolute dir outside the repo> <bench | orbits | sheet> <sonnet | haiku>
```

It runs [the shape dogfood's launcher](../shape-dogfood/run.sh) with `PACKET` set to this folder.

| Path | What |
|---|---|
| `draft-api.md` | "The draft API" of the shape draft and of the stage 2 draft, cut out by program on 2026-11-29 (each from its heading to "What to report"). If either section changes, cut it again |
| `tasks/bench.md` | one screen that holds, connects and arranges Programs of other languages (the workbench language's core) |
| `tasks/orbits.md` | circles whose markers play notes on a held instrument (the leg that is not a workbench: a Sequencer) |
| `tasks/sheet.md` | a printed sheet of nested boxes set in held typefaces (the second leg that is not a workbench: Page Layout) |
| `rules.md`, `brief.md` | the hand-in, the report's seven sections, the brief |
| `runs/<date>-<task>-<model>/` | each leg's hand-in, `REPLY.md`, `metrics.json`, `brief.txt`, the transcript |

## What could tilt it

- **The draft's snippets show a Program and a handle as arguments**, in placeholders, and text addresses have no snippet. A leg that copies writes handles.
- **The other languages are described in the task, not given as files.** A leg cannot open a held package's pages, so "could not read what a package declares" cannot show here.
- **Nothing runs.** A leg cannot find out that what it wrote would be refused.
- **The bench task's screen is a tree in words** ("an arrangement may hold arrangements"), as the shape dogfood's page task was.
