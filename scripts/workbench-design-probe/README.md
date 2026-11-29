# Workbench design probe: a naive agent designs the client language

Ben's proposal, 2026-11-29, for the fork in [the direction note](../../project/2026-11-29-workbench-in-workbench-direction.md): instead of testing our workbench language on blind agents, ask blind agents to design one. A fresh `claude -p` in an empty folder is told what a workbench, a package, a headless core and a client are, in plain words and with no notation shown, and hands in a reference page for a language that describes clients, six clients written in it, and a report.

It is a probe, not a trial: only the `kit` arm has a checker, and no arm has a pass or fail. The designs are read by hand for what the legs agree on unprompted, what each needs from the core, and whether a tool's own interface ends up inside the language (the note's open question 2).

## Run one leg

```
scripts/workbench-design-probe/run.sh <fresh absolute dir outside the repo> <free | js | fluent | kit> <sonnet | haiku | fable>
```

`PROBE_TASK=sheet` gives a `kit` leg `kit-arm/task-sheet.md` in place of the workbench task: a language for a printed sheet of nested boxes, the leg that is not a workbench (the stage 1 dogfood, leaf `7DHAxL`). `PROBE_BUDGET` caps the spend in dollars (default 5; 15 for `kit`). `PROBE_SETUP_ONLY=1` sets the folder up and starts no agent. The leg is recorded under `runs/<date>-<arm>-<model>/`. Never Opus (the launcher refuses it).

## The four arms

| Arm | The leg gets | The notation |
|---|---|---|
| `kit` | the kit's `START.md`, `API.md`, `docs/`, and the define, seam and package READMEs; `kit-arm/task.md`, `kit-arm/rules.md`; a `check.sh` that runs [the define trial's checker](../define-trial/README.md) with `--lang client` | a Dialect and a Grammar built with the kit, and six Programs in the generated builder |
| `free` | `brief.md` only | the designer's choice |
| `js` | `brief.md` only | one plain JavaScript file of calls; no new syntax, no JSX, no second language in strings |
| `fluent` | `brief.md` only | one fluent builder chain as the file's default export |

**`kit` is the arm that is prompted as every earlier language-building leg was** (its brief is the Lens Bench trial's with the folder's contents changed), and the one to run first. The other three show no kit document and no notation: Ben called that a mistake on 2026-11-29, and they are kept as a reference for what the kit's shape costs. The kit arm leaves out the compose, run, page and draw pages, since the language the leg builds stands in their place; its task says so.

The background and the six clients are one text in all four arms (`kit-arm/task.md` holds a copy of `brief.md`'s; change both together).

## The six clients

Five are fixed, so designs can be compared: the usual IDE over one package; the same with two changes (what departing from a default costs); a synth of three packages and five programs; a classroom page (two programs of one language, one read-only, tools scoped to one of them, a button that acts on a text); a player with no text. The sixth is the designer's own, with a client its language cannot say. The plot package and the classroom page are the non-game, non-founding leg ([the overfit ruling](../../project/2026-11-27-founding-example-overfit.md)).

## A record

The findings of the twelve legs of 2026-11-29 are in [the findings doc](../../project/2026-11-29-workbench-design-probe-findings.md).

`DESIGN.md`, `REPORT.md`, `examples/` (the hand-in; a `kit` leg hands in `client.dialect.js`, `client.grammar.js`, `examples/`, `REPORT.md`, and its `log.jsonl` holds one line per checker run), `REPLY.md` (the closing reply), `brief.txt` (the brief as sent), `metrics.json` (cost, turns, seconds, from the transcript's result line), `transcript.jsonl.gz`, `stderr.txt`, `wall.txt`.

## What the probe cannot show

- **Whether a design can be played.** A `kit` leg's language builds on the Definition API, but no leg builds a reader or a core.
- **Whether a design is easy to write.** The designer wrote its own examples. A second round (a fresh Haiku given one design's `DESIGN.md` and a new client to write) would test that; it is not built.
- **The brief is the experiment.** It names packages, inputs, outputs, knobs, views and the core's facts and actions, because a designer needs them; a concept every leg shares may come from those words and not from the problem.
- **One run per cell.** Twelve legs show a spread, not a rate.
