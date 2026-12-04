# Findings: Bench modules probe, round 1

*2026-12-04, session 43, leaf `0bsBsX`. The probe of [the native definitions design](2026-12-04-bench-native-definitions-design.md): four blind legs (Sonnet and Haiku) each defined a workbench's language as a Bench module and wrote one Program in it, from [the module reference](../scripts/bench-lang-trial/drafts/modules1/modules.md) on [round 4's core](../scripts/bench-lang-trial/drafts/round4/bench.md). Tasks: the FM synth with a velocity-curve lambda and two params added (`task-fm-module.md`), and langplay as the non-game leg (`task-langplay-module.md`). Files and reports: `scripts/bench-lang-trial/legs/modules1/`.*

## The numbers

Marks and flags from `bash scripts/bench-lang-trial/check-modules.sh <leg folder>`; lines with `wc -l`.

| Leg | Difficulty | Lines (module + Program) | GUESS / STRAIN | Checker flags | Meets the task by hand |
|---|---|---|---|---|---|
| FM, Sonnet | 2 | 214 + 27 | 13 / 2 | 1 (`.title("epiano")`, text) | yes |
| FM, Haiku | 4 | 188 + 24 | 13 / 2 | 1 (the same) | yes |
| langplay, Sonnet | 3 | 288 + 8 | 8 / 4 | 1 (`.language("lisp")`, a data id) | yes |
| langplay, Haiku | 4 | 246 + 8 | 14 / 4 | 1 (the same) | **no**: six separate ports applied in a fixed order, so a pick and an edit sent in one step can be reordered |

What I checked by hand: every builder field form against the task; the Programs against the given values; the key-on steal and key-off release; the check's cases and sites; the step's ordering of inputs; and leftovers of the JavaScript API (none in any file: no type strings, no `ctx`, no `kernels`).

## What worked

- **The builder and the Program.** Every leg called it easy, including both Haiku legs, which scored the task 4 overall. All four Programs read as intended with no string standing for a name: `.operator(a, ratio: 1, …, envelope: body)`, `.cable(from: m, to: a, amount: 1)`, `.carrier(a)`. Haiku: "the name in the first argument is visibly a declaration."
- **Names, forward use and labeled arguments** took no guesses at all.
- **Ranges** read naturally. Langplay Sonnet called the ranged `depth` with its literal check "pleasant".
- **Value outputs as `out` state fields** were liked ("I like that outputs are state fields").
- **Param capture** was clear from "a param is an id".

## What the legs hit, by how many

| Finding | Legs | Recommendation |
|---|---|---|
| **Where the hooks' bodies go.** The `language` block showed signatures only | 4 of 4 | The block holds the bodies; show one whole hook |
| **The hooks cannot see the Program's name**, so both FM legs added `.title("epiano")`, repeating the `let` | 2 of 2 FM | Every builder value has `name: String`, its `let`'s name |
| **How a name becomes text** | 4 of 4 | A name prints as its identifier in braces; `String(<n>)` converts |
| **A union pattern with several fields**, and `at` among them | 4 of 4 | Core (round 5): a pattern binds fields by name, in any order, and may leave some out |
| **An optional lambda or param field** (`((P) -> R)?`, `Param<f64>?`), and wanting a default lambda | 2 of 2 FM | Every field form applies to every type; a lambda field may take a default lambda |
| **Copying the Program into the state** for `text` and the views (FM: the whole patch; langplay: eight outputs out of `analysis`) | 4 of 4 | `text` and the views get `p` too; value outputs stay state fields (see below) |
| **Ids that come from a data file** (language ids) stay strings, and init needs a fallback the check already rules out | 2 of 2 langplay | `name <Name> from <file path>`: names a data file declares |
| **Kit names in scope without `use`** (`Report`, `Level`, `Site`, `site`, `Clock`, `Time`, `Rng`, `Param`, `param`) | 2 | List them |
| **Ranges:** subtypes of their base? a default after a range? negative bounds? where `.clamped()` gets its bounds? | 4 | A ranged number is a subtype of its base; defaults and negative bounds allowed; `.clamped()` takes the range of the place it goes to |
| **The merged-union input:** Sonnet used it and lost the per-input maxes; Haiku missed it and broke the order | 2 of 2 langplay | Say under Event inputs, not only in the table, that separate inputs share no order; one union list does, with one max |
| **A State holding a library record** with no way to make an empty one | 2 of 2 langplay | Core already allows `<Rec>()` when every field has a default: a library record meant for state gives them |
| **A library function meeting a module's record** (`order` and `Cable`) | 2 of 2 FM | A record is shared by `use`, as a function is; the task's own fault in part |
| **Field names:** singular reads well in the chain and oddly in hooks (Sonnet: `p.operator[n]`); Haiku chose plural and its chain reads oddly (`.ops(a, …)`, `.envelopes(body, …)`) | 2 | Name a field for its step, singular; say so |

## Calls made (Ben may overrule)

- **Value outputs stay `out` state fields.** Langplay copies eight of them out of `analysis`. Passed over: value outputs as functions of the state, which would end the copying but add a seventh hook. It would be right if the next probe's legs copy again once `text` and the views read `p`, because the copying would then be outputs alone.
- **One max for a merged union input.** Passed over: a max per case. The max sizes a queue, and one total sizes it correctly; the per-kind limits langplay had only matter if one kind floods the others, and the page already keeps the first and the latest.
- **Names from data files** are adopted into the design for the next probe. Passed over: a String checked by `check`, the legs' fallback. That is the stringly typing Ben ruled out, at the one place the design still allowed it.

## Next

Revise the reference as above into `drafts/modules2/modules.md` and rerun the same two tasks with fresh legs, so the rounds compare. The core items (the union pattern, `[]` for an empty typed list) go into round 5 of the core draft (`m6U61N`).
