# Shape dogfood: a recursive shape, on paper

The paper dogfood of [the recursive shape draft](../../project/2026-11-29-recursive-shape-draft.md) (leaf `DhdhAm`; Ben's rulings 1 and 5 there, 2026-11-29). A blind `claude -p` agent gets the kit's documentation as it is, the draft's API section with **both** spellings of a nested value (the literal, and a call per named shape: the draft's question 2, option B), a task and rules, and writes a Dialect, a Grammar and three Programs it cannot run. Nothing is built, so there is no checker: the hand-ins are read by hand.

The question: free to write named things that refer to each other, a nested value, or a mix, and free to spell a nested value as a literal or as calls, what does a leg write, and why?

```
scripts/shape-dogfood/run.sh <fresh absolute dir outside the repo> <boxes | page> <sonnet | haiku>
```

| Path | What |
|---|---|
| `draft-api.md` | what a leg is given of the draft: its "The draft API" section, cut out by hand on 2026-11-29, plus "A call for a named shape", written by the integrator from option B's one-line sketch. If the draft's section changes, cut it again |
| `tasks/boxes.md` | a printed page of nested boxes (Page Layout's core: the leg that is not a workbench) |
| `tasks/page.md` | the panels of a screen: side by side, stacked, or sharing a place |
| `rules.md`, `brief.md` | the hand-in, the report's six sections, the brief |
| `runs/<date>-<task>-<model>/` | each leg's hand-in, `REPLY.md`, `metrics.json`, `brief.txt`, the transcript |

## What could tilt it

- **The draft's two worked snippets are the two tasks' own structures** (a document of boxes; rows and columns), in placeholders. A leg that copies a snippet writes a nested value. Named things have no snippet of that size in `kit/API.md`.
- **The call form was written by the integrator in an afternoon**, not designed: one paragraph and one snippet.
- **Nothing runs.** A leg cannot find out that what it wrote would be refused.
