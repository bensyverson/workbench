# Workbench design probe: a naive agent designs the client language

Ben's proposal, 2026-11-29, for the fork in [the direction note](../../project/2026-11-29-workbench-in-workbench-direction.md): instead of testing our workbench language on blind agents, ask blind agents to design one. A fresh `claude -p` in an empty folder is told what a workbench, a package, a headless core and a client are, in plain words and with no notation shown, and hands in a reference page for a language that describes clients, six clients written in it, and a report.

It is a probe, not a trial: there is no checker and no pass or fail. The designs are read by hand for what the legs agree on unprompted, what each needs from the core, and whether a tool's own interface ends up inside the language (the note's open question 2).

## Run one leg

```
scripts/workbench-design-probe/run.sh <fresh absolute dir outside the repo> <free | js> <sonnet | haiku>
```

`PROBE_BUDGET` caps the spend in dollars (default 5). The leg is recorded under `runs/<date>-<arm>-<model>/`.

## The two arms

| Arm | The notation |
|---|---|
| `free` | the designer's choice: a format, a syntax of its own, or calls in a programming language |
| `js` | one plain JavaScript file of calls; no new syntax, no JSX, no second language in strings |

The difference between the arms is what holding a language to JavaScript costs or buys at this level. Everything else in the brief is one text (`brief.md`).

## The six clients

Five are fixed, so designs can be compared: the usual IDE over one package; the same with two changes (what departing from a default costs); a synth of three packages and five programs; a classroom page (two programs of one language, one read-only, tools scoped to one of them, a button that acts on a text); a player with no text. The sixth is the designer's own, with a client its language cannot say. The plot package and the classroom page are the non-game, non-founding leg ([the overfit ruling](../../project/2026-11-27-founding-example-overfit.md)).

## A record

`DESIGN.md`, `REPORT.md`, `examples/` (the hand-in), `REPLY.md` (the closing reply), `brief.txt` (the brief as sent), `metrics.json` (cost, turns, seconds, from the transcript's result line), `transcript.jsonl.gz`, `stderr.txt`, `wall.txt`.

## What the probe cannot show

- **Whether a design can be built**, on the kit's Definition API or at all. No leg builds a reader.
- **Whether a design is easy to write.** The designer wrote its own examples. A second round (a fresh Haiku given one design's `DESIGN.md` and a new client to write) would test that; it is not built.
- **The brief is the experiment.** It names packages, inputs, outputs, knobs, views and the core's facts and actions, because a designer needs them; a concept every leg shares may come from those words and not from the problem.
- **One run per cell.** Four legs show a spread, not a rate.
