# Composition glue: three layers for "two rovers, both add to the tally"

*2026-12-02, session 35. A draft to dogfood, not a ruling. Input: [the slice try findings](2026-12-02-slice-try-findings.md) and Ben's critique that the original workbench had arbitrary JS lambdas and free rein over its DSLs. Serves: survey (rover, site, tally), Lens Bench (a non-game), and the language playground (a non-game).*

> **Corrected 2026-12-02, same day, after the legs ([findings](2026-12-02-composition-glue-findings.md)):** the recommendation below ("F and G first") was wrong. Fan-in was no fix for any of the five tasks, and three of them reach into a package (a site probe family, a lens fan view, a log). The findings doc has the corrected order. The text is as it was written.

## What the request needs

Ben asked for two rovers that both add to one tally. Today `wb check` stops at S112 (`an input takes one wire`). Reading the survey shows **two gaps, in two layers**:

1. **The tally side.** `tally.in.mark` is an Event input; two producers cannot feed it. That is the workbench file's gap: the kit has no merge.
2. **The site side.** `site.in.probe` is a *value* (one point). Two rovers want two probes, and a single point cannot hold both. That is the package's gap: the site's author wrote one probe, and a person composing cannot add another.

So a fix at one layer is not enough, and none of the fixes is "an agent writes a package". The question is what a person composing may say, in rising power and risk.

## The three layers (diverge)

| Layer | A person says | The kit guarantees | Fixes |
|---|---|---|---|
| **F. Fan-in** | several `.wire`s into one Event input | records merge in instant order, then wire order; a value input still takes one wire (S112), since two values have no merge | the tally side |
| **G. Glue part** | a small part inline in the workbench file: typed ports and one step lambda in the kit's own subset | it is a part: checked, deterministic, replayed, its lambda runs in the CPU tier; nothing outside its ports is reachable | an adapter between two seams: pick one of two values, alternate, count, convert a value to an Event, merge two lists |
| **X. Extension** | a file beside a package that adds a port or a member to it | an extension only makes more programs legal, never changes what a legal program means; hashed and listed apart from the package | the site side: a probe family |

The original workbench's lambdas map to G, not to X: a lambda between two DSLs is glue. A lambda *inside* a DSL (X) is a fork.

## Draft syntax

**F** changes no syntax. An Event input accepts any number of wires.

```js
.wire(<rover1>.out.<event>, <consumer>.in.<input>)
.wire(<rover2>.out.<event>, <consumer>.in.<input>)      // merged: by instant, then by the order of the lines
```

**G** is a part the workbench file builds itself. Its ports are typed by seam strings (the same strings a Dialect uses); its step is a lambda in the kit's subset (the lambda parser's restrictions, no `$`).

```js
const <glue> = glue("<name>")
  .in({ <a>: "<seam>", <b>: "<seam>" })
  .out({ <c>: "<seam>" })
  .state({ <n>: "<type>" })                            // optional
  .step((inp, state) => ({ <c>: <expression over inp and state> }));
```

It is held with `.part(<glue>)` and wired like any part. A seam names its frame (`point2@m`), so edges and conversions apply as they do for a package.

**X** is not drafted. The legs are asked what they would want to write, with no syntax given, and the answers set the draft (see the elicitation task).

## Dogfood (one batch, per the batching ruling)

Fresh blind legs, Sonnet plus at least one Haiku, get this draft, the kit's author documents, a task, a rule set, and no checker for F and G (neither exists yet; the output is reviewed by hand, as in the M3 dogfood). Each leg answers **per layer**: what it reached for, what it guessed, what the draft left unsaid.

| Task | Workbench | Layers it uses | Non-game |
|---|---|---|---|
| T1 | survey: two rovers, both add to the tally (Ben's words) | F, then G or X for the probe | no |
| T2 | survey: a rover whose speed halves when its last sample was worth more than 10 | G (a value in, a value out) | no |
| T3 | Lens Bench: show two prescriptions' ray fans in one chart and one shared EFL readout | F or G | yes |
| T4 | Playground: two source texts, both parsed, their results in one log | F, G | yes |
| T5 | elicitation: T1 with no draft for the site side; say what you wanted to write | X | no |

## Decision in advance (if the legs agree)

Recommend **F and G first**, X after: F is a few lines in the wire check and the queues; G is a new part kind but reuses the CPU tier and the part machinery; X is the open mechanism and waits on T5. Nothing here changes what a legal program means today (S112 for a value input stays).
