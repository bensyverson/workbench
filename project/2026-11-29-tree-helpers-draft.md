# Helpers for checks over a nested value: a draft

*2026-11-29, session 16, leaf `VYdMWH`. A design draft by the integrator, not built and not ruled. It follows [the recursive shape draft](2026-11-29-recursive-shape-draft.md) (Rulings 8) and answers what [its paper dogfood](2026-11-29-shape-dogfood-findings.md) says three legs wanted and could not write. The part headed "The draft API" is written to be handed to blind agents. Nothing here was probed: the shape it rests on is being built (leaf `jA3o7s`).*

> **Built provisionally 2026-11-29 (leaf `IPlWVx`), still not ruled.** "The draft API" is built as written; [kit/define's README](../kit/define/README.md) ("Helpers for checks over a nested value") says how. The two things under "What I did not verify" are now known. A check is handed the matcher's branch choices without a second match: the matcher records each node as it matches and drops a `oneOf`'s losing branches with theirs. "Never used" does point at the declaring call for a name an opening argument declares: it is the opening call. Where the build says more than the draft: only an object or a list is a node (a `<cell>` that took its `ref` branch is not one, as the draft's second bullet implies); the two codes are B018 (a second use) and B019 (never used); `use` on a ref whose namespace no `name()` declares is D011 (an input, a state's names); a namespace is "once" when any of its refs says so; nodes come in the order of the shape's keys, not the value's.

## The recommendation

1. **`ctx.nodes("<slot>")`**: a check asks for every value of a named shape inside a slot's arguments, in the order written, each with its shape name, its parent and a place an error can point at.
2. **`ctx.error(…, { at: <node>.at })`**: the `at` a check already passes (a call, since `752c7d7`) may also carry a path inside that call's argument. The message names the place as B004 does.
3. **`ref("<ns>", { use: "once" })`**: the Grammar says that each declared name of `<ns>` is named exactly once through this spec, and the kit refuses a name used twice or never. This is the one the legs paid most for (about 20 lines each, in all three), and it is data, so it goes in the Grammar and not in a check.

Why build any of it: the shape removes "a node inside itself" by construction, but a tree whose leaves name declared things (what all three legs wrote) still needs "placed twice" and "placed nowhere", and every leg wrote a walker by hand to get them, guarded at each step against a value that had already failed its shape.

## What the legs wrote

`grep -n "placed twice\|placed nowhere\|const walk" scripts/shape-dogfood/runs/2026-11-29-*/lang.grammar.js` lists them. The Sonnet page leg's check is 60 lines, of which the walk, its guards ("Runs even when a value failed its shape, so every step is guarded") and the two name checks are about 40; its report expects "many tree languages would repeat" them. Every error it raises points at the whole `.<slot>(…)` call, with the path spelled into the message by hand.

## The draft API

*What a blind agent is given, with `kit/START.md`, `kit/API.md` and the shape draft's API. Words in angle brackets are yours to choose.*

### Each name used once

```js
shapes: {
  <cell>: oneOf("<row>", ref("<ns>", { use: "once" })),
  <row>: { <rowKey>: listOf("<cell>") },
},
```

- `ref("<ns>", { use: "once" })`: across the whole Program, every name declared in `<ns>` is named exactly once by an argument written through this spec. A second use is refused at the second, naming where the first is; a name never used is refused at the call that declares it. Both are B codes of the kit's, so you write no check.
- `use: "atMostOnce"` refuses only the second use: a declared name may go unused.
- A `ref("<ns>")` without `use` counts toward neither: another slot may still name the same thing freely.
- With `name("<ns>", { within: "<construct>" })`, "once" is once per instance of `<construct>`.

### Walking a nested value in a check

```js
check(record, ctx) {
  for (const <node> of ctx.nodes("<slot>")) {
    // <node>.value   the value as written (the same object the record holds)
    // <node>.shape   its shape name, "<row>"
    // <node>.parent  the node that holds it, or null at the top of the argument
    // <node>.depth   1 at the top, counted in values of any named shape
    // <node>.at      where it is: pass it to ctx.error
    if (<node>.shape === "<row>" && <node>.value.<rowKey>.length === 0)
      ctx.error("<code>", "<message>", { at: <node>.at, tip: "<tip>" });
  }
}
```

- `ctx.nodes("<slot>")` gives every value of a named shape in every call of `<slot>` in the construct being checked, parents before children, in the order written. In a slot's own `check(call, ctx)`, `ctx.nodes()` gives that call's.
- A value reached through a `oneOf` that names shapes is one node, with the shape of the branch it took. A plain value (a number, a string, a ref's name, an object with no shape name) is not a node: read it from its node's `value`.
- **A call whose argument did not fit its shape gives no nodes** (the kit has already said B004), so a check needs no guards against a malformed value.
- `ctx.error(code, message, { at: <node>.at })` places the error at that node: the call's line, and the place inside it said as the kit says it for B004 (`argument 1, key '<rowKey>', item 2`). `<node>.at` is `{ slot, name | index, arg, path }`; you may also write one by hand.
- `<node>.at.address` is the Argument address of the node (`arg.<tag>.<slot>:0.<rowKey>[1]`), for a runtime or a UI that must name it.

### What to report

Which of the three you used, and for what. Any check over your structure you still wrote by hand, and its length. Where a rule above made you guess.

## The questions, with the options passed over

### 1. Where "used once" is said

| Option | Verdict |
|---|---|
| **A. On the ref spec: `ref("<ns>", { use })`** | **Recommended.** The rule is about uses through one place in the Grammar (a panel placed in the layout, not a panel named by a wire), and the spec is that place |
| B. On the declaration: `name("<ns>", { placed: "once" })` | Passed over: it would count every `ref("<ns>")`, so a second slot that names the same thing (a wire, a focus) would break it |
| C. No option: a check counts with `ctx.nodes` or a `ctx.refs("<slot>")` | Passed over as the only way: about 8 lines per language with the walker, and each language words the refusals differently. It stays possible for a rule the option does not say (at least once, exactly twice) |

### 2. What the walker yields

Recommended: named-shape values only. Passed over: every value at every depth (a visitor per key and item), which makes the common loop filter by type; and a `visit` callback with enter and leave, which no leg's check needed (each kept a parent and a path, both given here).

### 3. An error at a nested node

Recommended: extend `at`. Passed over: a source position per node, which only a generated call per node could give (the shape draft, question 3); and a second option beside `at`.

## Seams for the build leaf

`kit/define/grammar.js` or wherever the check context is made (`ctx.nodes`, `at.path`); `kit/define/shapes.js` (the walk shares `matchShape`'s resolution of names and branches, so a node's shape is the branch the matcher took, never a second reading); `kit/define/validate-grammar.js` (`use` on a ref spec; refused outside a slot's args); the namespace resolution that reports B003 (the two new refusals, at build time, after every call is known); `kit/API.md`.

Must serve a language that is not a workbench: a document of boxes whose text flows are named, each flow held by exactly one chain of boxes.

## What I did not verify

- Nothing was run. Whether a check can be handed the matcher's branch choices without matching twice is read from the shape draft's seams, not from code.
- Whether "never used" can point at the declaring call for a name declared by an opening argument.

## Questions for Ben

*Questions 3 and 4 are in "The revision from the stage 1 dogfood", below.*

1. **Is `use` on a ref worth its surface**, or should the walker alone carry it (option C)? I recommend the option: three of three legs wrote the same two checks.
2. **`"once"` and `"atMostOnce"`, or `"once"` alone** until a language needs the other? I recommend both; a page with a hidden panel is the second.

## The revision from the stage 1 dogfood

*2026-11-29, session 17, leaf `oP67kO`, by the builder (agent "shapes"). [The stage 1 dogfood](2026-11-29-stage1-dogfood-findings.md) ("New, from these legs") ran four blind legs on the built helpers; the independent review of `436eaca` added two findings. Each item is fixed with a red-first test, or passed over with its reason. The tests are in `kit/define/test/tree-revision.test.js` (a printed sheet of boxes and stories) and `kit/define/test/shapes-review.test.js` (a company of seats). The helpers stay provisional.*

| Item | Outcome |
|---|---|
| 1. B019 cascades from a refused call (and the review's finding 9: its cause, and that an out-of-bounds override does the same) | **Fixed.** While a call the kit refused for its shape could have named a namespace through a `use` ref, no name of that namespace is B019. Tests: "a story in a page the kit refused is not also 'never used'", "a refused call that takes no story hides nothing", "an override that puts a page out of bounds is refused alone", and the review's probe "a call refused for its shape does not also report its names as never used" |
| 2. `ctx.nodes` gives nothing when any part of the call misfits | **Not changed: the builder recommends keeping it, and it is Ben's to rule** (open question 3 below). Nothing was built, since the recommendation is the behavior as it stands |
| 3. The line of a nested value (B003, B004, B018 and a check's `at` land on the builder call's line) | **Passed over, for its own leaf.** The walk from a call to the literal at a path exists once, in `kit/page/writeback.js` (`callAt`, `walkPath`, private to the page). Using it from `kit/define` means moving it into shared code (`kit/parse`) and having the page import it, and `kit/page` was another agent's this session; a second copy in `kit/define` would be two walkers to keep in step. It also needs the Program's text, which the builder has only when the host passes `file` to `check` and `build`, so a diagnostic made at the call has to be placed again at `analyze`. Nothing blocks it but that order of work |
| 4. Own words | **Fixed, in part.** `ref("<ns>", { use, tip })` puts the Grammar's fix line on B018 and B019 (tests: "ref(ns, { use, tip }) gives B018 and B019 the Grammar's own fix line", "a tip on a ref is a non-empty string beside use (D011)"). A number past `min`, `max` or `whole` now says what to give, as `above` and `below` did ("a number past its min, max or whole says what to give"). **Passed over:** a `oneOf` of exactly one key written as optional keys and a check to get an own message. That is a tip on a shape entry, which is open question 4 below and was not to be built |
| 5. A `oneOf`'s misfit lists four forms and cuts the rest | **Fixed.** Every form is listed, each cut at 60 characters (test: "a value that fits no form of a oneOf is told every form, each shortened, none cut") |
| Review finding 8: B018 is not always at the second use | **Fixed.** Uses are judged in the order the Program made its calls, not root first (the review's probe "B018 is placed at the use the text makes second", and "B018 is at the second use in the order the calls were made") |

Items 6 to 8 of the dogfood's list (a key required only below the top; a subtree reused with names of its own; a string's minimum length, an empty-object branch, a ref from the root to a `within` name) were not in the leaf and are not touched.

### Open question 3, for Ben: does `ctx.nodes` give the nodes that fit when part of a call misfits?

Built provisionally: **no, as before** (option A). A leg asked for the nodes that did fit, so that its own checks would show in the same round as the kit's B004.

| Option | Verdict |
|---|---|
| **A. None while the call has a refusal** (as built) | **Recommended.** A check is written against a whole tree: "exactly one box holds the lead", "no story is poured nowhere", "the shares of a row add up to 12". Handed part of a tree, each of those reports a mistake the author did not make, and the kit cannot take it back, because the check is the language's. That is item 1's cascade again, in code the kit does not own; item 1 could be fixed only because B019 is the kit's. The cost is the one the leg paid: a language's own errors come a round after the kit's |
| B. The nodes with no refusal at or under them | Passed over. Under a `oneOf` of shape names (what every leg wrote) a misfit anywhere makes every `oneOf` above it fit no form, and a `oneOf` that fits no form keeps no nodes, so today's matcher would give almost none; giving them means keeping the nearest form's nodes, a second reading of a value the matcher refused. And a node's `parent` would be a node the check never sees, or null where the value has a parent |
| C. The nodes of each argument that fits (a `rest` of trees, one of them refused) | Passed over for now, and the nearest to worth having: each argument is whole or absent, so no node lies about its parent. It still miscounts across arguments ("each story once across the pages") |
| D. Option A, and an option on the call for B or C (`ctx.nodes("<slot>", { partial: true })`) | Passed over until a language shows a check that is right on part of a tree |

Ben would pick C or D if a workbench's checks are per node (a row with no cells) rather than per tree, and one round matters more than a false count. Note that a construct's check over several calls already sees part of what was written when one call is refused and another is not: that is as before, and it is the same trade.

### Open question 4, for Ben: may a shape entry carry its own tip?

**Not built.** Three legs wrote a `oneOf` of exactly one key as optional keys and a check, to say the misfit in their own words. `data(<shape>, { tip })` on a `shapes` entry (where `depth` already sits) would put a Grammar's fix line on a B004 found in that shape. Open: whether the tip replaces the kit's line or follows it, which entry's tip a nested misfit takes (the innermost named shape's, which the matcher already records as `shape`), and whether a tip per `oneOf` form is wanted instead. `ref(ns, { use, tip })` above replaces the kit's fix line and leaves its message alone; a shape's tip would most simply do the same.

## Rulings

**Ben, 2026-11-29, session 17.** Asked whether to keep all three helpers (`ctx.nodes`, `at` with a path, `ref(ns, { use })`) with both `"once"` and `"atMostOnce"`: "Okay, we can include all 3". The integrator reads that as both questions answered yes; `"atMostOnce"` was named in the question put to him. The helpers are no longer provisional; their revision from the legs' complaints is leaf `oP67kO`.

**Ben, 2026-11-29, session 20.** Asked every open question with the integrator's recommendation: "Yes to all recommendations". So open question 3 is option A (`ctx.nodes` gives nothing while the call has a refusal, as built). Open question 4 had no recommendation in this draft; the integrator recommended leaving a shape's tip unbuilt until another trial asks for it, and that is the answer.
