# Composition glue: what seven blind legs found

*2026-12-02, session 35. Seven legs (Sonnet on T1 to T5, Haiku on T1 and T3) answered [the glue draft](2026-12-02-composition-glue-draft.md) by hand: no checker, F and G did not exist. Their answers: `scratchpad/glue-legs/ANSWER-*` (not kept; this doc is the record). Ben's request in T1 is the one that failed in the real artifact.*

## The draft was wrong in its recommendation

**Fan-in (F) was not the fix for any of the five tasks.** Six of seven legs ruled it out, and T1-haiku showed why: the rovers send no Events, the tally already has one producer (the ground), and a value input with two producers has no merge. My draft said "F and G first"; it did not reach the blocker. F stays a small, correct kit rule for Event inputs (two producers into one tally is real), but it is not on the critical path. *(Corrected in the draft, same day.)*

## What each task needed

| Task | Needed | Layer | What the legs did |
|---|---|---|---|
| T1 two rovers, one tally | the site takes two probes | **package** (a port family or `many` value input) | Sonnet: a glue part alternating the two points (works, half the samples per rover). Haiku: refused to fake it, wrote a probe family and said so. Both said the site side is the gap |
| T2 rover slows after a rich sample | a value in, a value out, a state | **G** | clean, difficulty 2; the glue repeats the rover's base speed (it cannot read it) |
| T3 two ray fans in one chart | the lens `fan` view takes the other part's fan | **package** (new ports and a draw change) | Sonnet: tabs, said overlay is inexpressible. Haiku: wrote the package delta (two output ports, four inputs, the draw) |
| T4 two sources, one log | a log of strings | **package or G with strings** | Sonnet: a numeric log, called it unfinished; no string ops in the CPU tier |
| T5 elicitation: the site side | an extension that reaches the runtime | **X** | invented `defineExtension` and a `probes` hook; says the draft never shows how an extension reaches `step`; prefers `many: true` on the port |

**Three of five tasks reach into a package.** Ben was right that extension may be the reason to tackle this next. Glue answers one of five cleanly.

## Glue (G): what the draft left unsaid

Every leg that used it hit the same holes, and three invented three different shapes for the first:

- **State update:** `.next((inp, state) => …)` (T1, T2), `step` returning `{ state }` (T4), or `{ out, state }`. Pick one: **`step` returns `{ out, state }`**.
- **State init:** a field needs `init:` (T4's all-zero first result was never logged).
- **An Event input in `inp`:** a list of this step's records (T2 assumed it).
- **Reading a param or a part's value:** a glue part cannot read the rover's speed, so numbers are written twice (T2).
- **A view or readout:** glue has nothing to show (T3, T4 invented `.readout`, a tab).
- **Strings:** none in the CPU tier, so no text log (T4).
- **Frames:** whose `m` a glue part's point is in (T1 gave it its own and an identity edge).

## Other gaps the legs hit

- **Views over several parts** (T3): a stack needs a 2-D frame on each view, and the lens `fan` view has none; a view reads only its own part's state.
- **Keys for two instances** (T1-haiku): two rovers' drive Controls both bind WASD and the arrows (S121); the docs do not say how keys split.

> **Corrected 2026-12-02 (session 36):** the S121 claim in the line above is wrong. Two rovers' equal `drive` declarations are one shared Control, with no diagnostic; S121 is a warning between *different* Controls that bind one key ([workbench/README.md](../kit/workbench/README.md#the-page)). Verified with `node scripts/wb/wb.js` on scratch copies of `examples/survey`.

- **An example cannot be imported** into a workbench file (T3: the lens Program written twice).
- **Family syntax already exists:** `in: { probe: { each: "<ns>", seam, default } }` wired as `.wire(scout.out.at, ground.in.probe.scout)` is a port family the kit has today (T1-haiku used it). It needs the site's Grammar to declare probes by name.

> **Superseded 2026-12-02, same day:** this section converged early on glue and one extension shape. [The options doc](2026-12-02-composition-and-friction-options.md) lists the behaviors wanted, every way to enable each, and a staged path, and replaces it. The text below is as it was written.

## Recommendation (for review before building)

Stage by cost, and say what each buys.

1. **Make the survey's site take named probes with an `each` family** (package work, no new kit mechanism). Ben's request then works the way he asked: one tally, one ground, two rovers. Do this first, as an example edit, and prove it with the request suite.
2. **Glue as drafted, fixed:** `{ out, state }`, `init`, the Event input as a list, a readout, and param reads. A small new part kind over the CPU tier. Strings stay out until the CPU tier has them.
3. **Extension (X), shaped by T3-haiku and T5:** an extension file beside a package that adds input ports with inert defaults, state copies, and a draw layer. Two hooks matter: a new view that reads base state plus the new inputs, and a *sweep* (the base step runs once per member of an input, T5's `probes`), which is what a one-probe package needs to take two. Conservative by construction (old programs, default inputs: unchanged); hashed and listed apart from the package. Try this shape, and the glue fixes, together in the next batch.
4. **Fork** (the already-ruled backstop) stays the answer when an extension cannot say it.

Not recommended now: value fan-in with a merge rule (`many: true`). It is T5's own alternative and is simpler, but it fixes only value inputs, and a family already does that and names the producer.

## Decisions made without Ben

| Call | Passed over | When that would be right |
|---|---|---|
| Fix the survey with a family before any new kit mechanism | build the extension mechanism first | if a family cannot be declared from a Grammar by a person composing (it needs the package author) |
| Glue steps return `{ out, state }` | `.step` plus `.next` | if two lambdas read better to a blind agent |
| Glue stays string-free until the CPU tier has strings | a string subset just for glue | if logs are the common glue use |
