# The recursive shape, dogfooded on paper: three legs

*2026-11-29, session 15, leaf `DhdhAm`. The paper dogfood Ben ruled on [the recursive shape draft](2026-11-29-recursive-shape-draft.md) (Rulings 1 and 5). The packet and the records are in [scripts/shape-dogfood](../scripts/shape-dogfood/README.md). Three blind `claude -p` legs got the kit's pages, the draft's API with both spellings of a nested value (a literal, a call per named shape) and a task, and wrote a Dialect, a Grammar and three Programs they could not run. Read by hand by the integrator; nothing was built or checked.*

## The answer

**All three wrote a mix: named things for what has an identity, a nested value for the structure.** None wrote the structure as named nodes that refer to each other, which is what all three kit legs of [the design probe](2026-11-29-workbench-design-probe-findings.md) wrote when the kit had no recursive shape. **On the spelling they split by model: both Sonnet legs wrote the literal, the Haiku leg wrote the calls.**

| Leg | Structure | Spelling | Cost | Seconds | Its difficulty |
|---|---|---|---|---|---|
| boxes, Sonnet | styles and flows named; boxes one nested value | literal | $0.45 | 89 | 2 |
| page, Sonnet | panels named; arrangements one nested value | literal | $0.37 | 93 | 2 |
| page, Haiku | panels named; arrangements one nested value | calls | $0.04 | 144 | 3 |

Cost and seconds: each record's `metrics.json`.

## Why, in their words

- **A tree, because nothing refers to an arrangement.** Sonnet (page): panels "have an identity, so a misspelled one gets the kit's did-you-mean. Arrangements are never referred to, so nesting them reads like the screen and avoids cycles and orphans." Sonnet (boxes): nesting "avoids the checks that named boxes would need for cycles, orphans and boxes placed twice."
- **The Haiku leg tried all named things first and dropped it:** "the share of each child then sits in a separate declaration from the child, and 'placed nowhere' and 'placed twice' were about the same reference, so the Program had to say everything twice."
- **The literal, because keys say what a position does not** (Sonnet, boxes): "named keys (`share`, `across`, `down`) read more clearly than positions, and a call takes only one rest list while a box has two."
- **The calls, because they are easier to balance** (Haiku): a nested literal's braces "nest deeper than the call form and are harder for a small model to balance."

## What the call form's write-up got wrong

The call form was one paragraph and one snippet of the integrator's, and the Sonnet page leg found its hole: when a call's first argument may be an options object, nothing says how the kit tells it from a first child, "since a call returns a plain object too". It avoided calls for that reason. So one of the two votes for the literal is partly a vote against an underspecified call. A designed call form has to answer it (a branded value, or options last).

## What the legs wanted and could not write

For the build leaf (`shape-build` in [the plan](2026-11-29-workbench-language-plan.md)):

- `listOf(shape, { min: 1 })`, beside the `rest` minimum added today (Sonnet, page; Haiku met the same with an empty `listOf`).
- "Every declared name is used exactly once": both page legs and the boxes leg wrote placed-twice and placed-nowhere as their own checks, about 20 lines the Sonnet page leg expects "many tree languages would repeat". It suggests an option on a `ref` namespace.
- A walker over a nested value (each node, its shape name, its parent, its address), and a `ctx.error` that points at a nested node and not the whole call.
- Whether an object shape refuses an unknown key: the pages do not say, and a leg's refusals depend on it.
- What a `oneOf` reports when a value fits one branch but for one field, and whether mutually recursive shapes count one level or two toward the ceiling of 64.

## What this does not show

- **Three legs, one run each.** The split on spelling is one Haiku against two Sonnets.
- **The draft's two worked snippets have the tasks' own structures**, in placeholders, and named nodes have no snippet that size in `kit/API.md`. The Haiku leg did try names first and argued its way off them, which is evidence the choice was made; the Sonnet legs do not say they tried.
- **Nothing ran.** No leg could learn that what it wrote would be refused.
- **The boxes task contradicted itself** (two columns of one flow; a flow held by two boxes refused). The leg resolved it with a `continues:` key and said so. The integrator's error, not a finding about the draft.

## For Ben

**Recommendation: build the shape with both spellings, the literal first.** The tree is not in doubt: three of three chose it with names available, for reasons that are about the problem (nothing refers to an arrangement). The spelling is in doubt in a useful way: the model that most needs help balancing brackets chose the calls. The literal is what the record, the addresses and the checks are, so it is built first and loses nothing; the call form is then designed properly (the options-or-child question answered) and dogfooded again before it is built. You would pick the literal alone if a second spelling of every tree is too much surface, which the smaller-API rule argues for.

This also bears on the tree-or-flat decision for the workbench language (leaf `mfCMDO`): on this evidence the page is a tree whose leaves name declared things. That decision still waits for the stage 1 dogfood on the built shape.
