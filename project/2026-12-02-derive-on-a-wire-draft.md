# Derive on a wire: a draft to dogfood

*2026-12-02, session 36. A draft, not a ruling. Stage 3 of [the options doc](2026-12-02-composition-and-friction-options.md): try a pure, stateless derive plus delayed reads before any glue part. Serves: Lens Bench and the language playground (non-games), and the survey. Not built: there is no checker, so legs answer by hand.*

> **Answered the same day:** five blind legs found that derive and readout carry little of these tasks; [the findings](2026-12-02-derive-on-a-wire-findings.md) recommend against building them as drafted. The text below is as it was written.

## The question

Seven blind legs wrote a "glue part" with state and a step lambda. How much of what they wanted is covered by something far smaller: a pure lambda on a wire, with `delay: true` as it stands?

## Choices weighed

| Choice | Covers | Why chosen or not |
|---|---|---|
| **Derive on a wire** (drafted) | B3 adapt, part of B6 | no new part kind, no state, no new names |
| A derived readout in the page tree (drafted) | B6 | a person sees a computed number without a package change |
| A value expression at an input (`.input(<part>.in.<x>, <lambda over several outputs>)`) | B3 with several sources | a second way to connect; ask legs if one source is not enough |
| A kit-held `latest` of an Event (hold the last record as a value) | B2, the T2 shape | it is state; leave it unoffered and see who needs it |
| Glue part with state and step | B2, B3, B6, B7 | what this draft tries to avoid |
| Packages ship `log`, `hold`, `counter` | B2, B7 | needs no kit change; legs may say a package is the answer |

Deliberately left unoffered, so that the legs' reaching for it is a finding: several sources into one derive, memory, strings.

## The draft (this is the text a leg is given)

A wire may carry a **derive**: a pure arrow function applied to what crosses it.

```js
.wire(<part1>.out.<output>, <part2>.in.<input>, { derive: (<v>) => <expression> })
.wire(<part1>.out.<output>, <part2>.param.<param>, { derive: (<v>) => <expression> })
```

- `<v>` is what the output sends: the value on a value wire, one record on an Event wire. The result must fit the input's seam (or the param's type).
- On an Event wire a derive that returns `null` drops that record.
- The function is pure: it reads only `<v>`, numbers it writes itself and `Math`. No `$`, no state, no other part.
- `<v>` is in the producer's frames; the result is read as already in the consumer's. No edge conversion applies to a derived wire.
- A derive replaces `rename` and `set` on that wire; writing both is refused.
- `delay: true` is as before: the consumer reads the previous instant's snapshot.

A **readout** is a cell of the page tree that shows one value:

```js
{ readout: "<label>", of: <part>.out.<output>, derive: (<v>) => <expression> }   // derive is optional
```

It shows a number, a bool or a string, and follows a value output only.

## Tasks

| Task | Workbench | Ask | Non-game |
|---|---|---|---|
| T2 | survey | a rover whose speed halves after it takes a sample worth more than 10, until it takes one worth 10 or less | no |
| T3 | Lens Bench | two prescriptions' ray fans in one chart, and a readout of the difference of their EFLs | yes |
| T4 | language playground | two source texts, each parsed, their results listed together in one log, with a count of errors across both shown to the person | yes |

Legs: Sonnet on T2, T3 and T4; Haiku on T2 and T4. Each gets the kit's author documents, the workbench README, the packages its task names, this draft's "The draft" section and one task. Each reports, per part of the draft: what it reached for, what it guessed, what was left unsaid, and what it could not say at all and how it would have wanted to.

## What would decide it

- If derive and readout carry most of what a task needs, build them and do not build glue.
- If every leg needs memory (T2 is built to), the findings say which of `latest`, a package, or a glue part they reached for.
- If a task is blocked in a package (T3's chart), that is not derive's to fix: count it separately.

## Open before any build

- Frames on a derived wire: the draft switches conversion off, which is the simplest rule and possibly a trap.
- Whether derive retires `rename` and `set` outright (the smaller-surface rule says it should if it covers both).
- Where a derive's lambda is lowered and budgeted: the Kernel tier is enough for a pure expression.
