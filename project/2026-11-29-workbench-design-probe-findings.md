# The workbench design probe: twelve blind legs design the client language

*2026-11-29, session 15, leaf `S8Zlq6`. Ben's proposal for the fork in [the direction note](2026-11-29-workbench-in-workbench-direction.md): ask a naive agent to design a language for workbench clients, and see what it reaches for. The harness, the briefs and every record are in [scripts/workbench-design-probe](../scripts/workbench-design-probe/README.md). The designs were read by hand by the integrator; every judgment below that is not a count is the integrator's.*

## What ran

Twelve `claude -p` legs, each in a fresh folder: Sonnet, Haiku and Fable on four arms. Every leg got the same background (a workbench, a package, a headless core, a client, in plain words) and the same six clients to write.

| Arm | What the leg was given | What it handed in |
|---|---|---|
| `free` | the background; any notation | a reference page, six clients, a report |
| `js` | the background; one plain JavaScript file of calls | the same |
| `fluent` | the background; one fluent builder chain | the same |
| `kit` | the kit's own `START.md`, `API.md` and `docs/`, a task, rules and a real `check.sh`, as the Lens Bench legs were prompted | a Dialect, a Grammar, six Programs the checker builds, a report |

> **The first three arms were a mistake of the integrator's, corrected by Ben mid-session.** They hid the kit "to avoid anchoring", which answers what an agent invents without us and not what the fork turns on. Ben: "Look at how we prompted previous Workbench test arms (API.md etc). That's how we should prompt these tests." The `kit` arm is the one prompted that way. The other nine legs stand as a reference for what the kit's shape costs, and no more.

| Leg | Notation it chose or built | Cost | Seconds | Its difficulty |
|---|---|---|---|---|
| free, Sonnet | HTML-like tags, 15 elements | $0.28 | 123 | 2 |
| free, Haiku | an indented line format of its own | $0.03 | 197 | 3 |
| free, Fable | XML | $1.95 | 336 | 3 |
| js, Sonnet | `const` programs, one `client({ page, wires })` | $0.28 | 123 | 2 |
| js, Haiku | `const` programs, top-level `wire` and `link`, one `page(...)` | $0.03 | 176 | 3 |
| js, Fable | the same shape, with `when(isBroken(), …)` | $1.77 | 305 | 4 |
| fluent, Sonnet | a chain for programs and wires, a nested `.page(...)` | $0.29 | 130 | 3 |
| fluent, Haiku | a chain of id'd widgets, then `.layout(...)` over the ids | $0.04 | 198 | 3 |
| fluent, Fable | a chain for programs and wires, a nested `.page(...)` | $1.73 | 298 | 3 |
| kit, Sonnet | a flat chain of named parts placed by name | $0.78 | 210 | 2 |
| kit, Haiku | programs as child constructs, panes with a side and one arrangement | $0.29 | 352 | 3 |
| kit, Fable | a flat chain of named panes placed by name | $2.86 | 327 | 2 |

Cost, seconds: each record's `metrics.json` (the transcript's result line); the twelve cost $10.35 in all. **All three kit legs check clean** on the real kit, rerun by the integrator: `node scripts/define-trial/check.js scripts/workbench-design-probe/runs/2026-11-29-kit-<model> --lang client`. They made 6, 8 and 8 checker runs (`wc -l log.jsonl`). The Haiku kit leg marks clients 2 and 3 as partly fitting (`// REFUSED:` beside a Program that builds).

Blindness: no leg's tool calls named a path in the repository or `~/.claude`. Four wrote a scratch file in a temp folder beside their own.

## What every leg agreed on

Twelve of twelve, with no notation shown to nine of them:

- **A client is a fixed set of named programs**, each one package's, with a starting text.
- **Wires are explicit**, from an output to an input, declared apart from the page.
- **The page is rows, columns and tabs** over a closed set of tools: an editor, a problems list, a log, a knob, a readout, a transport, a time slider, a reset button.
- **A tool is a word of the language, not something written in it.** No leg put a tool's own interface in the language, and none left an escape hatch (CSS, a handler, a custom element). Every leg lists styling, conditions on values, computed values and custom drawing under "cannot say".
- **One run and one clock for the page**, so a transport names no program.

This is evidence for one reading of the direction note's open question 2: "defined in the workbench DSL" as the composition, wiring and layout of tools, not a language for the tools' own pixels. It is the reading every designer took unprompted. It does not rule on the question.

## Where the legs split

| Question | Count | Who |
|---|---|---|
| A shared knob is a declaration (`link`, `gang`, a page knob) | 5 | free Haiku, free Fable, js Haiku, js Fable, kit Haiku |
| A shared knob is one control with several targets | 7 | free Sonnet, js Sonnet, all three fluent legs, kit Sonnet, kit Fable |
| "Cannot edit" belongs to the program | 8 | both Haiku and Fable legs on free and js, fluent Haiku, all three kit legs |
| "Cannot edit" belongs to the editor | 4 | free Sonnet, js Sonnet, fluent Sonnet, fluent Fable |
| Starting text in a file | 7 | free Sonnet, free Fable, js Sonnet, js Fable, fluent Sonnet, fluent Fable, kit Sonnet |
| Starting text inline | 5 | every Haiku leg, kit Fable |

The Fable free leg states the principle behind the declaration side: say each fact once, as a property of the thing it is about, so two widgets cannot disagree. Both Sonnet legs that chose a control with targets named the cost themselves: the link exists only while that control is on the page.

## What the kit's shape cost

The two things every unconstrained leg chose are the two things the kit arms lost.

| | free (3) | js (3) | fluent (3) | kit (3) |
|---|---|---|---|---|
| The page is a nested tree | 3 | 3 | 2 | 0 |
| A program is referred to as a value or a bare name, not a string | 3 | 3 | 0 | 0 |

- **The layout tree.** All three kit legs wrote a flat layout: Sonnet and Fable give every widget a name and have `.row(…)` and `.column(…)` name each other, with `.page("main")` choosing the root; Haiku gives a pane a side and one arrangement, and refuses two clients' nesting. All three give the same cause: the kit has no recursive data shape and no construct that nests in itself. Fable adds that it "would likely keep named panes anyway" (a did-you-mean for free, one line to alter), at the cost that "a page reads bottom-up".
- **References.** In the js arm a program is a `const` and its knob is reached through it. In a single chain there is nowhere to bind a name, so the fluent and kit legs wrote `"lead.cutoff"`, each resolved by hand-written check code. Both Sonnet and Fable kit legs then had to require that a program is declared above the line that names it, which the kit's own `ref` does not require.
> **Corrected 2026-11-29, same session, on rereading [the spike](2026-11-29-workbench-as-a-dialect-spike.md)'s correction of its rows 2 and 5:** "declared above the line that names it" was the legs' choice of text addresses and slot checks, not the API's limit. A `ref()` may sit inside a data shape and resolves forward there (`data({ part: ref("part"), name: "string" })`), so `{ program, member }` as data would have kept the kit's own B003 and forward references. No leg found that, and the first spike did not either: it is a gap in what `kit/API.md` teaches. What the API does lack is the second step: checking `member` against what the named program's package declares.

- **The package's declarations.** No kit leg could read what a package declares. Sonnet and Haiku hand-copied a table into the language; Fable made each client restate it (`.uses("voice", { views, knobs, inputs, outputs })`). Each says nothing checks the copy against the real package. This is [the spike's](2026-11-29-workbench-as-a-dialect-spike.md) "Programs as argument values" wall, met from the other side.

## The gaps the kit legs reported

| Gap | Sonnet | Haiku | Fable | The spike's five |
|---|---|---|---|---|
| A Grammar cannot read another package's declarations | yes ("the largest") | yes | yes | beyond the five: Programs as values |
| No recursive shape, so no layout tree | yes | yes (as nested arrangement) | yes | new |
| A whole-Program check cannot point at a call | yes | | yes | yes |
| `ref` cannot name a member of a declared thing | yes | | yes | new |
| A data-only Dialect still declares `numberType`, `spaces`, `targets`, `slots`, `text(state)` | | | yes | yes |
| `rest(spec)` cannot say "at least one"; no option after a `rest()` | yes (option) | | yes (min) | new |
| A Program cannot name a file the check verifies | yes | | | new |
| An event record's fields, and port types across packages | yes | | | new |

Documentation errors the legs found:

- **The reserved code letters were wrong in two pages.** `kit/API.md` and `kit/docs/codes.md` listed nine; `kit/define/codes.js` reserves thirteen (`RESERVED_LETTERS`). The Haiku leg chose `K` and every Program failed with C005 until it changed; the Sonnet leg caught it by reading. **Fixed in this commit.**
- `suggest` appended no "Did you mean" when the candidates were parts of the argument (Fable's inference, which it marks unverified; Sonnet reports the appended text needs a full stop of the message's own). Not checked by the integrator.
- `record.md` does not say what a multi-argument call or a `rest()` after `name()` puts in the record (Sonnet, Haiku).
- `didYouMean` is exported and documented nowhere under `docs/` (Fable).

## What the core must offer

Named by most legs, across all arms, beyond the brief's list: wiring between programs as a thing the core does; a package's declarations readable before a run; each knob's default; several knobs set in one step; the recorded span and moving forward in it; what runs while a text has problems; whether a text rewinds with the run; whether a bad starting text counts as broken; a notice of change. These are a first list for [the direction note's](2026-11-29-workbench-in-workbench-direction.md) "run seen from inside".

## What it means for the fork

The integrator's reading, for Ben to rule on.

1. **The workbench level can be a kit Dialect today.** Sonnet and Fable built one in under six minutes at difficulty 2, with 16 and 21 of their own refusal codes, each tried on a throwaway Program by their own account; Haiku built one at difficulty 3 with two clients partly fitting. Ease is not what the fork waits on, which agrees with [the trial](2026-11-29-workbench-trial-findings.md).
2. **Ben's reason for the fork is borne out.** He said building it "may suggest ways we need to make Grammar or Dialect stronger". Three blind legs found eight gaps in one sitting, two of them the spike's, and the two largest (a recursive shape, a reference through a declared thing) are not the workbench's alone: any language with a tree in it, or with things that own named things, meets them.
3. **The staging in the direction note should change.** Its stage 1 is the spike's five general gaps. The probe says a recursive shape and a `ref` through a declaration belong in it, since they decide whether the workbench language is a tree of values or a flat list of names, and that choice should be made, not inherited from what the API cannot say.

## Ruled

**Ruled 2026-11-29, session 15 (Ben): the fork goes ahead.** "Okay, let's go ahead on it." The grounds are his own, quoted in [the direction note](2026-11-29-workbench-in-workbench-direction.md), and [the design probe](2026-11-29-workbench-design-probe-findings.md) bore them out. The plan is [the workbench language plan](2026-11-29-workbench-language-plan.md). On point 3, the integrator's view that tree or flat should be chosen and not inherited: "I like your take on the decision between tree of values or flat list of names."

## What this does not show

- **One run per cell.** Twelve legs show a spread, not a rate.
- **The packages were words, not files.** A kit leg could not have read a real package even with one in its folder, but a rerun with the trial's three packages would test that claim.
- **No design was used by anyone but its author.** A fresh Haiku writing a seventh client from one leg's reference page would test whether a design is easy to write, not only pleasant to read. Not built.
- **The integrator wrote the background, and it names the concepts** (packages, inputs, outputs, knobs, views, the core's facts and actions). The agreement on those may come from the words.
- **The kit arm left out four pages** the Lens Bench legs had (compose, run, page, draw), because the language being built stands in their place. A leg with `kit/compose/README.md` would likely have copied its handles.
