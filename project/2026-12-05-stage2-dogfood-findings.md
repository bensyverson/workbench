# Stage 2 dogfood: four blind legs write a Bench package

*2026-12-05, session 52, leaf `UMKJAZ`. Packet and rerun: [scripts/bench-pkg-dogfood](../scripts/bench-pkg-dogfood/README.md). Legs: `legs/<task>-<model>/`, each with its `REPORT.md`. Checker: `wb` at `ece357f4` (`cargo build -p wb-cli --release`). Read per [dogfooding.md](dogfooding.md): a leg's guess is friction in our context, not a spec.*

## The short answer

**The package design holds: four blind legs, two of them Haiku, wrote a workbench language as a module plus Programs, every one passes the checker and the build, and none needed a correction.** The friction is in the checker's messages after one mistake (one unresolved name gave 30 findings), in one spec gap the legs found the same way (a per-case limit on a merged input, which `[later.list]` was holding until "a user" asked), and in two checker gaps against the spec (a site path through an optional read, a lambda-typed name read before its step). Nothing ran `init` or `step` (no scheduler yet, `DlGHRP`), so every leg's run-time code is checked, not tested.

| Leg | Runs | Difficulty | GUESS / STRAIN marked | Lines (non-blank, own files) | Correction |
|---|---|---|---|---|---|
| langplay-sonnet | 2 | 2 | 3 / 3 | 253 | none |
| langplay-haiku | 1 | 3 | 2 / 1 | 268 | none |
| data-sonnet | 5 | 2 | 0 / 0 (8 unsettled points listed) | 441 | none |
| data-haiku | 3 | 4 | 0 / 0 (8 guesses, 3 strains listed) | 410 | none |

Counts: `grep -c 'GUESS:'` and `'STRAIN:'` over each leg's `*.bench`; lines are non-blank lines of the leg's non-`broken-*` files. Every leg's check was rerun by the main thread (`scripts/bench-pkg-dogfood/check.sh legs/<leg>`): all passed. Against the paper rounds (the modules probes, [the trial README's table](../scripts/bench-lang-trial/README.md)), where each data leg's corrected copy needed 3 to 47 changed lines, these needed none: the checker taught what the pages left loose.

## What the legs wanted, and the options

**1. Different limits per kind of input on one merged event input** (both playground legs; the task gives 8, 8, 4, 8, 8, 4). Sonnet used 8 for all and marked a STRAIN; Haiku used a total of 40. Options: (a) a per-case max in the port type (`[Input max 8, pick: 4, simplify: 4]` or a `max` on each case); (b) one port per kind, giving up the order across kinds the task needs; (c) a total max only, and say so in the docs; (d) a per-case max declared on the union's cases (`case pick(...) max 4`), so every port of the union shares it; (e) the host drops by rate, not the language. **Recommendation: (a) or (d), un-parking `[later.list]`'s "a per-case max on a merged input"**: it was waiting for a user, and two legs reached for it unprompted. (d) puts the limit with the case, which reads best when one union serves one port; (a) keeps the union a plain type. Filed as a leaf for a spec pass; the spelling is that pass's call.

**2. The checker's messages after one mistake cascade** (both data legs). One missing import gave 30 findings (A001 for every column, A034 "type of row is unknown" with a wrong fix, A066 "not a Column this Program declares" for a name whose declaring step had failed); one unlabeled lambda gave A012 twice, a tip naming the wrong label (`c:` where the field is `make:`), then A034 and A001. Options: (a) a poison type: an expression whose type failed to resolve produces no further findings; (b) mark follow-ons as such; (c) cap findings per statement; (d) fix-its: the missing `use` line, the missing label. **Recommendation: (a) plus the two fix-its and the deduped A012 with the right label**, one checker leaf. This is the largest cost the legs paid.

**3. A site path through a map whose name kind two fields declare** (data-haiku). `site(p.source[f].numbers[i])` gave `A048 p.source[f] may be none here`: `Frame` is declared by both `source` and `table`, so the map read is optional ([decide.plain-read]), and the checker treats a site path as a value read. bench-eval already gives an index the Program lacks the owner's site, so a site never fails. **Recommendation: a site path may pass through an optional read** (`[settle.site-paths]` says so; the checker stops refusing it). The other option, a message saying "a site path needs the entry's own path", keeps a refusal that protects nothing.

**4. A name typed by a lambda's result, read before its declaring step** (data-sonnet). `.filter((r) => r[revenue] > 0.0)` before `.derive(revenue, make: ...)` is refused with A036 (`Col.Value` against `f64`): the typed-name pre-pass gives a bare name its declaring field's type "before or after the step" (`[typed.declaring-field]`), but not when the type comes from a case's `-> T?` lambda result. This is a checker gap against the spec as ruled in session 51, and it moves a Program's own error ("read before it exists", the module's `check`) to a type error. **Recommendation: extend the pre-pass to declare-by-result names**, so the module's check sees the Program.

**5. Reading a file of a glob by a data name** (langplay-sonnet STRAIN; Haiku did the same unmarked). The grammars are `[String: String]` from `data/*.peg`, keyed by stem, and a language is a `Lang` from the JSON's ids, so the lookup is `grammars[String(l)]`. Options: (a) a glob map keyed by a name kind when one is declared from it (`name Grammar from grammars`), and a conversion between two kinds that share text; (b) `<n>.entry`-style reads across kinds; (c) leave it: a stem is data that is text, so the string key does not break rule 3. **Recommendation: (c) for now, parked in the backlog**, because it is one lookup in one task, and (a) adds a new conversion rule. Un-park when a second task needs two kinds joined by their text.

**6. How a port value is rounded and held** (langplay-sonnet GUESS). A ranged port type refuses an out-of-range value at the host; the task wanted it held to 1 to 24, so the leg took a plain `f64` and wrote `min(max(roundHalfUp(x), 1.0), 24.0)`. **Recommendation: a docs line in MODULES.md's ports section** saying a ranged port refuses rather than holds, and that holding is the step's (a core `clamp` would make that one call; not proposed until a second leg asks).

**7. Rules the pages left unsaid** (each leg settled it by the checker accepting it): whether `<Name>(<text>)` may run in `init` (yes, `[settle.name-from-text]`); whether a state record's construction omits its `out =` fields (yes); whether `[port.union]` is one list or a list per case (one list: Haiku read it both ways); whether UFCS on an imported function needs a bare import (data-haiku); how a typed row represents an empty cell (both data legs chose an absent key). **Recommendation: one docs pass over MODULES.md** stating each, with `[port.union]` reworded to "one parameter, a list of the union".

**8. The check script passed a broken Program refused for the wrong reason** (data-haiku, run 2: all five broken files failed on a missing import, and check.sh counted them). Fixed in the packet for the next round: a broken file refused by the checker passes only when the refusal is a code the task allows (`A066` for the playground's unknown language); otherwise it must check clean and report a problem when built. Also fixed: check.sh crashed when no broken file existed yet (data-sonnet, run 2).

## What went well, by the legs' own words

Typed columns end to end with no strings ("the best part", data-sonnet); `out <port> = <path>` outputs; `.entry` making the playground's check trivial; the A066 tip listing every id; nested builders in map fields; `use "csv"` with namespacing and the core prelude's shadowing (`min`, `max`, `count`) with no trouble.

## What this did not test

Run time: no hook ran. The legs' `step` and `text` are unexercised, so whether the port model serves the task at run time waits for `wb-run`. `tht9BZ`'s criterion (a dogfood package lowers and matches bench-eval) is now reachable on these legs' modules.

## Next

| What | Where |
|---|---|
| Per-case max on a merged input: spec pass (spelling (a) or (d)), checker, host | new leaf |
| Checker: poison type after an unresolved name, the `use` and label fix-its, A012 once with the right label | new leaf |
| Checker: a site path through an optional read; declare-by-result names in the pre-pass | new leaf (bench-check) |
| MODULES.md docs pass: items 6 and 7 | with the per-case max spec pass |
| A glob read by a data name | `project/backlog.md` |
