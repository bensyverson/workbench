# Shared values in a match: a draft

**Status: a partial draft, for Ben's rulings.** 2026-11-29, designer "shared-draft". It answers issues `GvlgFe` (items 1, 2, 3) and `eFQKDz` (item a), and the hang a verifier reported on the same day (three shapes, one shared object). The session's budget ended before every check ran: "What I did not verify" lists exactly what is missing. No product file is changed. A prototype of the recommendation exists as a patch script (Appendix B) and was compared with its oracle; the build is not done.

The matcher is `kit/define/shapes.js` (`matchShape`, `matchNamed`, `stands`, `carry`, the `Env`'s memo and `met`). Terms: a *value* is what an author passes as one argument; a *place* is a path inside it; a value *spells* a tree, the one you get by writing every object out at every place it is used.

## The recommendation

1. **A value is the tree it spells.** One object used in three places is three values. This is what the kit does today everywhere but in the matcher's memo (probe rows 1 to 7): the record holds three copies, an override changes one place, `ctx.nodes` gives three nodes, a misfit is reported per place. Sharing is the author's JavaScript, and nothing downstream sees it. No option that keeps identity in the record is recommended.
2. **Measure each argument once, before it is matched** (`spelled(value)`, a new function of about 30 lines). It walks the value as a graph, each object once, with no recursion. It finds two things: a value that holds itself, and how many values the tree spells (one object in *k* places counts *k* times, by adding the object's remembered count). Either refuses the argument with one B004 and nothing is matched.
3. **The matcher is then handed finite trees only, so the memo needs nothing about objects.** Delete the trail, `met.places`, `met.twice`, `met.own`, `here`, `pinned` and `heldBy`. `stands` keeps four conditions, all about counts. The three conditions of `stands` that no generator reached (`here`, `pinned` alone, `twice` for older entries) are deleted, not tested.
4. **The invariant of a reused match**, in one sentence a reviewer can test: *a match of name N on value v at place p may be reused wherever every depth it passed still passes and every depth refusal inside it sees the same count (per name, and in shapes down), because in a finite tree no value inside v is a value v is inside.*
5. **A value that holds itself** is refused by the measure, at the place where it first comes round, under any ring of shapes, in time linear in the objects walked: `<place>: this value is the one at <place above>: it holds itself, so it has no end`. One diagnostic, B004, whatever else is wrong with the value.
6. **Names that are each other with nothing in between** (which `defineGrammar` refuses, D036) become a precondition of the matcher: meeting one throws a `TypeError` that names D036. Today they are answered with a diagnostic, by machinery (`here`, `pinned`) that is the hardest part of the memo to prove, and without the memo one number under such names does not end (row 12).
7. **Three budgets, each with one job.** Levels of one name (64, ruling 3: what an author reads). Shapes down (512, ruling 9: the stack), asked of every shape, named or not, so shapes nested inline are bounded too. Values spelled per argument (new, recommended 100,000: time and memory). The first two are Ben's rulings already; the third is new and is question 2.
8. **Proved against the same matcher with reuse off**, over the first review's generator plus a classifier, with mutants. The prototype already agrees with its oracle on 75,170 generated values at the kit's ceilings and 74,370 at lowered ones, and with *today's* matcher with reuse off on every generated value that does not hold itself under a Grammar `defineGrammar` takes (rows 14 to 17).

## What the kit does today

All commands run from the scratchpad folder `/private/tmp/claude-501/-Users-ben-git-workbench/be804955-0a72-41fa-bd81-4f42219b982f/scratchpad` (`S` below); `KIT` is the worktree's `kit/` at 554f3ae. The probes' text is in the appendices, since a scratchpad does not last. Times are one run on a machine that was also running other agents: read them as orders of magnitude.

| # | Question | What happens (kit at 554f3ae) | Command |
|---|---|---|---|
| 1 | Record: one object at three places | three objects, none of them the author's; the matcher copies | `node S/shared-today.mjs KIT meaning` (line 1) |
| 2 | Record and content key against fresh copies | equal JSON, equal `canonical` text (`kit/build/key.js`) | same (line 2) |
| 3 | `ctx.nodes` | three nodes, three objects, three addresses | same (line 3) |
| 4 | A misfit in the shared object | once per place (3 diagnostics) in an org chart with no `oneOf`; once in all under a `oneOf`, which is the `oneOf`'s own rule and the same for fresh copies (1 and 1) | same (lines 4, 4b) |
| 5 | An override at one of the three addresses | changes that place only: gaps `9, 4, 4` | same (line 5) |
| 6 | Write-back to an address inside `const <spacer> = {…}` used three times | refused: `H011 the argument at … is \`spacer\`, not a literal` | same (line 6) |
| 7 | Write-back to a literal beside it | written | same (line 7) |
| 8 | GvlgFe 1: one leaf used twice under a `oneOf` of three names that share a key | 8 deep 219 ms, 9: 569 ms, 10: 1,689 ms, 11: 5,584 ms; two fresh leaves: 0 ms at each depth | `node S/shared-today.mjs KIT reuse` |
| 9 | GvlgFe 2: `v.a = v; v.b = v` under a ring of *k* shapes | 2^k B004s: 8 shapes 256, 12: 4,096, 16: 65,536 (262 ms), 18: 262,144 (1,067 ms); under one shape, 2 | `node S/shared-today.mjs KIT ring` |
| 10 | eFQKDz a: an org chart where each team holds the same team twice, *n* levels (*n* + 1 objects) | walked as 2^(n+1) − 1 nodes: 14 levels 32,767 nodes, 56 ms; 16: 131,071, 229 ms, heap 276 MB; 18: 524,287, 980 ms, 1.2 GB; 20: 2,097,151, 4.5 s, 3.1 GB, and a record of 26 MB | `node S/shared-today.mjs KIT dag 12 14 16 18 20` |
| 11 | GvlgFe 3: lists nested inline, no name | 1,200 pass; 2,000 pass `defineGrammar` and `.check()` throws `RangeError`; 5,000 overflow `defineGrammar` itself. 5,000 lists under a *named* shape: B004 | `node S/shared-today.mjs KIT inline` |
| 12 | The verifier's hang (`net: oneOf("net", "wire", recordOf("part"), "string")`, `wire: "net"`, `part: {…}`; one `pins` object used twice) | **Isolated.** (a) `defineGrammar` refuses these shapes: D036 for `net` and `wire`; only a direct `matchShape` reaches it. (b) With the memo off, **the single number `1` matched against `wire` does not end**: no object, no sharing. A value is "held" only if it is an object (`isObject` in `matchNamed`), so a number goes round `net → net` and `net → wire → net` to the ceiling of 64 per name, two ways a level. (c) With the memo on, fresh objects end in 6 ms because the memo cuts it; one shared object sets `met.twice`, the memo is off, and (b) is what runs. So it is GvlgFe 1 meeting D036 shapes, as the verifier suspected, and the root is that only the memo ends such shapes | `sh S/shared-ring.sh KIT 8`; with the memo off: `sh S/shared-ring.sh S/shared-today-nr/kit 6` (after `sh S/shared-mk.sh <repo root>`) |
| 13 | What the suite asks of the budgets (fast suite over an instrumented copy; 453 processes, 179,112 arguments matched) | Outside the five files that test limits on purpose: at most **19** values in one argument, **14** shapes down (at 8 levels), **4** levels of one name, 2.33 shapes per level (`kit/page/test/writeback-nested.test.js` is the heaviest). In the limit tests: 140,001 values (`shapes-review.test.js`), 514 shapes down, 64 of one name, 4 shapes per level. 26 arguments in all spell more than 100 values, 10 more than 1,000 | `sh S/shared-full.sh <repo root> measure` then `node S/shared-measure-report.mjs S/shared-measure.jsonl 5` |

The prototype (recommendation 2 to 6; `S/shared-proto-patch.py`, kits made by `sh S/shared-mk.sh <repo root>`):

| # | Question | What happens | Command |
|---|---|---|---|
| 14 | Rows 8, 9, 10 on the prototype | one leaf used twice, 11, 14 and 40 deep: 2, 0, 1 ms. Ring of 16, 18, 64 shapes: 1 B004, 0 ms. Org chart of 20 and 60 levels: 1 B004, 0 ms (over 100,000 values); 14 levels (32,767 values) builds as today | `node S/shared-today.mjs S/shared-proto/kit reuse 11 14 40`; `… ring 16 18 64`; `… dag 14 20 60` |
| 15 | Prototype against itself with reuse off | seeds 1 to 5, 400 Grammars × 40 values each: 75,170 values, 0 differ. With ceilings of 3 (one name), 12 (shapes) and 60 (values): 74,370 values, 0 differ. The same with every shape refused past the nesting ceiling: 74,370, 0 differ | `sh S/shared-verify.sh "1 2 3 4 5"` (sections 1 to 3) |
| 16 | Prototype against **today's** matcher with reuse off | every difference is a value that holds itself (924 to 967 per seed, plus the 35 hand cases that differ, all of which hold themselves) or a Grammar `defineGrammar` refuses (2,272 to 2,500 per seed). No other difference in 5 seeds | same (section 4; `differences by kind`) |
| 17 | Mutants of the prototype | 8 of 8 seen: each of the four conditions of `stands`, the value's identity in the memo, the measure's count ceiling, the measure counting a shared object once, and what an unnamed shape asked of the nesting ceiling | `sh S/shared-mutants.sh` |
| 18 | Row 12 on the prototype | every case throws `TypeError: the shape net is itself with nothing in between, which defineGrammar refuses (D036)` at once | `sh S/shared-ring.sh S/shared-proto/kit 6` |

A side finding from row 16: for a value that holds itself under a `oneOf` whose forms tie, today's matcher says only `argument 1: fits none of its 2 forms: n1 | n2` (GvlgFe item 4, the lost place). The measure names the place.

## What a shared object means: the options

**(a) A value is the tree it spells; sharing is at most an optimization. Recommended.** It is what rows 1 to 7 show the kit already means. The record is plain data, keyed and hashed by its text, so it cannot say "the same object" and stay what it is. Write-back edits a literal by its address: one `const` used at three addresses is one piece of text that three addresses would edit, and the page already refuses it (H011, row 6) with the right fix (`write the literal at the call, or declare a param`). Diagnostics per place are right when the places are different places in the tree. Nothing changes for an author. And the matcher does not even need sharing as an optimization: results carry paths, so a match cannot be reused across places, only across the trails that reach one place, which sharing does not affect.

**(b) Refuse or warn about sharing past some bound.** Refusing all sharing is a wrong refuse: `const <spacer> = {…}` used twice is ordinary JavaScript, and a loop that reuses one options object is common. Verdict: do not refuse sharing itself; refuse only what it can cost, which is the size of the tree (the value budget of recommendation 7). That is (a) plus a budget.

**(c) Match the graph, expand the record after.** The output is still tree-sized: `Found.nodes`, the errors, the refs and the record all have one entry per place. Matching each object once would also need every result re-addressed per place, which is the same work. And it would make depth, which is a property of the place, a property of the object. Verdict: no. It buys nothing rows 14 and 15 do not already give.

## A memo that survives sharing

What a match of a named value depends on, beside the value, is what it asks of where it stands: how many values of each name it is inside, how many shapes down it is, and (today) whether the trail holds an object that is inside it. The third is the whole difficulty, and it can only be true of a value that holds itself: the trail's values are the value's ancestors on one path, and an ancestor inside its own descendant is a cycle. A value that merely shares objects never changes that answer. So `met.twice` guards against cycles by watching for sharing, which is why one reused object turns reuse off everywhere.

The recommended memo: key by name, `recordOf` key, place and the value itself, as today; each match keeps `most` (per name, the deepest a value inside passed), `steps`, `exact` (the counts a depth refusal spelled out) and `step`. It stands when those four answer the same (the invariant in recommendation 4). Cycles are refused before the matcher starts.

The adversarial cases, and what each cheaper key does with them:

| Case | A cheaper key that breaks | The recommended memo |
|---|---|---|
| The same object too deep at one place and shallow enough at another | a key of the object alone (hash-consing by identity) reuses the deep refusal or the shallow pass | two places are two memo entries; the count conditions decide each |
| The same place under two names (a `oneOf`'s branches) | a key of place and value without the name gives one branch's result to the other | the name is in the key |
| Names that are each other (aliases) | `here` and `pinned`: the two conditions nobody's generator reached; without them a number does not end (row 12) | not matched at all: a precondition, checked by a walk up the names open at this place, and a `TypeError` |
| Inside a value that is itself shared | `met.twice` turns everything off; a per-subtree "contains a twice-met object" flag still pins every match above the shared object, on the path where reuse matters most | sharing is not looked at |
| Met before the first sharing is noticed | entries made before `twice` flips need their own rule (the third unreached condition) | there is no flag to flip |
| The record's form of a value at the call's place (`recordPicksOther`) | a key without the value's identity | identity stays in the key; the record's form is made of fresh objects, so it is a tree too (argued from the code, not separately tested: see "What I did not verify") |

Per-subtree tracking and "a match records whether it contains a twice-met object" were weighed and passed over: both keep the trail, `pinned` and `here`, add a field, and still cannot be shown to end without the memo.

## A value that holds itself

Refused by `spelled`, before any shape is read. Code B004, at the place where the walk meets an object it is inside, naming the place of that object above. Cost: each object is entered once. Under a ring of 64 shapes: 1 diagnostic, 0 ms (row 14).

What changes for an author: the message no longer names a shape (`this <node> holds itself` becomes `this value is the one at <place>`), and a value that holds itself gets that one diagnostic and no other, where today its other misfits are listed too. The measure walks every key of a plain object, not only the keys the shape takes, so a back-pointer under a key the shape does not take (`<node>.parent = <its holder>`) is reported as holding itself, where today it is `has the key 'parent', which this shape does not take`. Both refuse. This cannot refuse a value the matcher would take: every shape that takes an object walks all of its keys or refuses it, and `enumOf` takes strings and numbers only (`validate-grammar.js`).

## One budget or several

| Budget | Counted in | Figure | Its one job | What the suite needs (row 13) |
|---|---|---|---|---|
| `DEPTH_CEILING`, and a shape's `depth` | values of one name, on the way down | 64 (ruling 3) | what an author can read and a Grammar can declare. With cycles refused up front it no longer has to end anything | 4 outside limit tests |
| `NESTING_CEILING` | shapes on the way down: each name, object, list, record, `oneOf`, `data()` | 512 (ruling 9, the integrator's) | the stack: the matcher goes down one call per shape, and V8 overflows from 1,090 cold (kit/define README, "Depth") | 14 outside limit tests; at most 4 shapes per level anywhere in the suite |
| Values per argument (new) | every object, list and leaf the tree spells | recommended 100,000 | time and memory: today about 2 µs and 1.5 to 2 kB of heap per named node (row 10: 131,071 nodes, 229 ms, 276 MB) | 19 outside limit tests |

**Shapes nested inline (GvlgFe 3).** One bound can cover it: ask `NESTING_CEILING` of every shape, not only of a named value. The prototype's `--uniform` flag does this and agrees with its oracle (row 15, section 3). Its cost: a named value exactly at 512 whose own object is shape 513 is refused, so the README's "256 levels through an object's key" becomes 255; nothing outside the limit tests comes within 498 shapes of it. The overflow inside `defineGrammar` itself at 5,000 inline shapes is a second site (the validators' own recursion) and wants the same count there: a shape more than 512 shapes inside its spec can match nothing. Not prototyped.

**Evidence for ruling 9's unit.** Counting shapes, the heaviest real Grammar in the suite spends 2.33 shapes per level and reaches 14. Counting levels of the value would be simpler to say to an author, and the measure could refuse past a level count before matching; but the stack is spent per shape, a Grammar may spend up to 11 per level (README), and no level figure of 64 or more leaves headroom for that Grammar. The evidence supports keeping shapes as the unit and 512 as the figure; real use is 36 times below it.

## Seams for the build

- `kit/define/shapes.js`: add `spelled` and `VALUE_CEILING`; call the measure once where a match starts (`matchArg`, `branchOf`, and the two direct `matchShape` calls in `record.js`: a fresh `Env` is the mark; the prototype keeps a `gated` flag on `met`, the build should find a cleaner seam). Delete `Step`, the trail, `met.places`, `met.twice`, `met.own`, `Asked.heldBy`, `Asked.here`, `Asked.at`, `Matched.trail`, `at`, `pinned`, `heldBy`, `here`, the `held` branch and the second lookup. The prototype's file is 441 lines against 452 with the measure added.
- `matchShape`'s `oneOf` reads `env.trail.length` to ask "inside a named shape": it becomes `env.asked !== undefined` (the prototype missed this once; the oracle hid it because both sides threw alike, and only the comparison with today's matcher showed it).
- The D036 precondition: tests that hand `matchShape` such shapes on purpose must change to expect the throw.
- `kit/define/validate-shapes.js` / `validate-grammar.js`: the inline count at `defineGrammar` (and eFQKDz b, the ring of 1,600 names, is the same recursion and is not designed here).
- Docs: kit/define README ("Depth", "Matching"), `kit/API.md` (the three limits an author can meet), the recursive shape draft's ruling 9 if Ben rules.
- A non-founding workbench this must serve: a page-layout outline, a netlist and an org chart are the probes' Grammars; none is DMG, fields or data.

```yaml
tasks:
  - title: "Measure an argument before it is matched, and cut the matcher's memo down to counts"
    description: "Recommendations 2 to 6 of project/2026-11-29-shared-values-in-a-match-draft.md, as ruled. Opus: the change is small but each line is a soundness claim, and the reviews of the last two memo changes each found a wrong reuse."
    criteria:
      - "The skipped probes of GvlgFe items 1 and 2 and of eFQKDz item a are unskipped and pass, with their time bounds loosened to 10 times the measured time"
      - "A value that holds itself is one B004 at the place it comes round, under rings of 1, 16 and 64 shapes"
      - "The verifier's probe (shapes-verify-3, three shapes and one shared object) ends: a TypeError naming D036"
      - "The matcher equals the same matcher with reuse off over 5 seeds of the generator, at the kit's ceilings and at lowered ones, and every listed mutant is seen without a timeout"
      - "The matcher equals the matcher before this leaf with reuse off on every generated value that does not hold itself under a Grammar defineGrammar takes"
      - "The measure equals a brute count of the written-out tree on small generated values, shared and not"
      - "shapes.js no longer holds trail, twice, own, pinned or here"
  - title: "Ask the nesting ceiling of every shape, at the call and in defineGrammar"
    description: "GvlgFe item 3, after Ben rules on ruling 9. Sonnet: a counted check in two walkers, with the red tests already written."
    criteria:
      - "The skipped probe 'a shape nested inline past the matcher's stack' passes"
      - "5,000 shapes nested inline are refused by defineGrammar with a code, not a RangeError"
      - "The README's levels-per-way figures are measured again and corrected"
```

## How it is proved

- **The reference** is the new matcher with its lookup forced to miss (the oracle that meant something last time), plus one more that this design makes possible: *today's* matcher with reuse off, which must agree on every value that does not hold itself (row 16). The second is what shows the meaning did not move.
- **The generator** is the first review's (`rs-compare.mjs`: five families, knots tied in a quarter of the values, hand cases). The lines it could not reach last time (`here`, `pinned` alone, `twice` before the flag) do not exist in the design. What remains to reach: each of the four count conditions, in both directions. Lowered ceilings (3, 12, 60) put small values at them.
- **Mutants that must die**, each alone and without relying on a timeout: the eight of row 17. The verifier's finding that `own.delete(trail)` and `stands` hide each other does not carry over, since `own` is deleted; the build must still check that no two of the remaining conditions hide each other, by running each mutant alone (done: 8 of 8) and each pair (not done).
- **The measure has no oracle yet**: both sides of row 15 share it. It needs a brute count of the written-out tree on small values.
- **Time bounds as tests**: lower bounds tight, upper bounds loose (evidence.md). One leaf used twice 40 deep, a ring of 64, an org chart of 60 levels, each under 1 s where the prototype takes about 1 ms.

## What I did not verify

- **The kit's own tests against the prototype.** `sh S/shared-full.sh <repo root> proto` is written and was not run, so I do not know which existing tests the build changes (those asserting `this <node> holds itself`, and those matching D036 shapes directly, certainly).
- **The 140,001-value argument in `kit/define/test/shapes-review.test.js`** was not opened: a figure of 100,000 would refuse it, and I do not know whether that test is a limit test of size or needs the value.
- **The claim that a record's form (`recordPicksOther`) is always a tree of fresh objects** is argued from reading `matchShape`'s returns, and covered only through the generator's `lambdas` family, not by a test aimed at it.
- **The measure against a brute count**, and the measure's own cost per builder call on small arguments (the override bench, `scripts/override-bench`, was not run).
- **Pairs of mutants**, and a count of how many generated cases reach each condition of `stands` (the verifier's question: of its 6,000 cases, 2,127 reached the lookup; I have no such count for the prototype).
- **The wording of the two new messages** and whether the value-count message should name the first object used twice. Not dogfooded with fresh agents.
- **The `defineGrammar` side of inline nesting**, and where between 2,000 and 5,000 it overflows.
- **Memory per node** is read off one run's heap (row 10), not isolated.
- **The verifier's probe file itself** (`kit/define/prerelease/shapes-verify-3.prerelease.js`) was not run; row 12 rebuilds its case from the coordinator's description.
- Times were taken while other agents ran.

## Questions for Ben

1. **Is a value the tree it spells?** Recommended: yes (option a). Pick otherwise if a workbench should let one object stand for "the same thing in two places" (a shared style, an instance): that is a name declared by a slot and referred to with `ref()`, which the kit has, and I would still not put identity in the record.
2. **A budget of values per argument, and its figure.** Recommended: 100,000, counting every object, list and leaf. It is about 0.2 s and 200 MB in the worst case measured; real arguments in the suite hold 19 at most. Pick 10,000 if a page should never pause for a match (about 20 ms); pick a count of objects and lists only if a large table of numbers written under `listOf("number")` must pass.
3. **A value that holds itself gets one diagnostic and no other, with no shape name in it.** Recommended: yes. Pick otherwise if the shape's name in that message matters more than deleting the trail: then the matcher keeps a check at each named value, and the message, but still needs the measure for size.
4. **Names that are each other reaching the matcher: a `TypeError`, not a diagnostic.** Recommended: yes, since `defineGrammar` refuses them and no author can write them. Pick otherwise if `matchShape` is meant as a public entry for shapes no Grammar checked.
5. **Ruling 9: shapes or levels, and 512.** Recommended: keep shapes and 512, and ask it of every shape. The cost is one level at the very edge (256 becomes 255 through an object's key). Pick levels only together with a cap on the shapes one level of a Grammar may spend.
6. **Should `DEPTH_CEILING` stay at 64 now that it ends nothing?** Recommended: leave ruling 3 alone; it is the limit an author reads.

## Rulings

**Ben, 2026-11-29, session 20.** Asked every open question with the integrator's recommendation: "Yes to all recommendations". So: a value is the tree it spells; the budget is 100,000 values per argument; a value that holds itself gets one diagnostic and no other; names that are each other reaching the matcher throw a `TypeError`; ruling 9 stays shapes, 512, asked of every shape; `DEPTH_CEILING` stays 64.

> **Built, 2026-11-29, leaf `gB1mZn`.** What the draft says above of the kit "today" is the kit before it. The build differs from the prototype in these ways. (1) The measure ([`kit/define/spelled.js`](../kit/define/spelled.js)) runs where no shape is above the value (`env.met.steps === 0`), so there is no `gated` flag. (2) A handle counts as its record form (4 or 5), not as 1, or a record read again could spell more than the call it came from and be refused. (3) "This cannot refuse a value the matcher would take" was wrong the other way round: the matcher also reads inherited and non-enumerable keys (`k in v`), which the measure does not walk, so a class whose two getters return itself would have taken 2^512 matches; an object left that way twice on one path is now refused. (4) A value refused as too deep has its own level asked at most 64 shapes further. (5) Stack, measured again with the build: overflow from 1,015 shapes (1,090 before), from about 520 on half a stack; an object's key allows 255 levels. (6) The memo's rule is in [`kit/define/shape-memo.js`](../kit/define/shape-memo.js). The proofs are `kit/define/prerelease/shapes-verify-3.prerelease.js`: 12 mutants, each alone and in pairs (two carry mutants were not seen by any generator, and are seen by a hand case). Against the matcher at `4577588` with reuse off, 5 seeds of the draft's compare script gave differences only of values that hold themselves (858 to 967 a seed) and Grammars `defineGrammar` refuses (2,272 to 2,500), plus the 35 hand cases that hold themselves.

## Appendix A: shared-today.mjs

```js
// What the kit's matcher does today with a value in which one object is reachable at more than one place.
//   node shared-today.mjs <kit dir> [section=all] [sizes...]
// <kit dir> is the folder that holds define/ (the repo's kit/, or a copy of it). Sections: meaning, reuse, ring,
// dag, inline, define. Languages: a document outline for a page-layout tool, a circuit netlist, an org chart.
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";

const [kitDir, section = "all", ...sizes] = process.argv.slice(2);
if (!kitDir) { console.error("usage: shared-today.mjs <kit dir> [section] [sizes...]"); process.exit(2); }
const at = (f) => pathToFileURL(resolve(kitDir, f)).href;
const K = { ...(await import(at("define/index.js"))), ...(await import(at("define/shapes.js"))) };
const { defineDialect, defineGrammar, name, data, oneOf, listOf, run, siteOf } = K;
const P = await import(at("page/index.js"));
const B = await import(at("build/key.js"));
const want = (s) => section === "all" || section === s;
const ns = (dflt) => (sizes.length ? sizes.map(Number) : dflt);
const plain = () => defineDialect({ name: "plain" });
const timed = (f) => { const t = performance.now(); let r; try { r = f(); } catch (e) { r = `THREW ${e?.name}`; } return [r, Math.round(performance.now() - t)]; };

// a document outline: three kinds of block, each holding blocks under the same key
const OUTLINE = {
  block: oneOf("section", "aside", "figure"),
  section: { "title?": "string", "gap?": data("number", { min: 0, max: 64 }), "body?": listOf("block") },
  aside: { "note?": "string", "body?": listOf("block") },
  figure: { "src?": "string", "body?": listOf("block") },
};
const seen = [];
const outline = () => defineGrammar(plain(), { root: "doc", shapes: OUTLINE, constructs: { doc: { opens: [name()],
  check: (_r, ctx) => { seen.length = 0; for (const n of ctx.nodes("body")) seen.push(n); },
  slots: { body: { kind: "decl", args: [data("block")], once: true } } } } });
const nested = (n, leaf) => { let v = leaf; for (let i = 0; i < n; i++) v = { body: [v] }; return v; };

if (want("meaning")) {
  const g = outline();
  const spacer = { title: "spacer", gap: 4 };
  const doc = () => ({ title: "page", body: [spacer, { note: "n", body: [spacer] }, spacer] });
  const fresh = () => ({ title: "page", body: [{ ...spacer }, { note: "n", body: [{ ...spacer }] }, { ...spacer }] });
  const r = g("d").body(doc()).build();
  const f = g("d").body(fresh()).build();
  console.log("meaning 1. record: the shared object's three places hold", r.body.body[0] === r.body.body[2] ? "ONE object" : "three objects (copies)", "| none is the author's object:", r.body.body[0] !== spacer);
  console.log("meaning 2. record of the shared value equals the record of fresh copies:", JSON.stringify(r.body) === JSON.stringify(f.body), "| canonical text equal:", B.canonical(r.body) === B.canonical(f.body));
  g("d").body(doc()).check();
  const spacers = seen.filter((n) => n.value.title === "spacer");
  console.log(`meaning 3. ctx.nodes: ${seen.length} nodes; ${spacers.length} are the spacer, as ${new Set(spacers.map((n) => n.value)).size} objects (the author's own: ${spacers.some((n) => n.value === spacer)}), at`, spacers.map((n) => n.at.address).join(" | "));
  const bad = { title: "spacer", gap: 400 };
  const ds = g("d").body({ title: "page", body: [bad, { note: "n", body: [bad] }, bad] }).check();
  const dsFresh = g("d").body({ title: "page", body: [{ ...bad }, { note: "n", body: [{ ...bad }] }, { ...bad }] }).check();
  console.log(`meaning 4. a misfit in the shared object, under a oneOf: ${ds.length} diagnostics (fresh copies: ${dsFresh.length}):`, ds.map((d) => d.message.replace(/^.*?: /, "")).join(" || "));
  const org = defineGrammar(plain(), { root: "org", shapes: { team: { "size?": data("number", { max: 9 }), "teams?": listOf("team") } }, constructs: { org: { opens: [name()], slots: { top: { kind: "decl", args: [data("team")], once: true } } } } });
  const big = { size: 40 };
  const dOrg = org("o").top({ teams: [big, { teams: [big] }, big] }).check();
  console.log(`meaning 4b. the same in an org chart with no oneOf: ${dOrg.length} diagnostics, at`, dOrg.map((d) => d.message.replace(/: [^:]*$/, "")).join(" || "));
  // an override at one of the three addresses, and write-back to a text that shares by a const
  const HERE = pathToFileURL(resolve(import.meta.dirname, "shared-outline-fixture.mjs")).href;
  const TEXT = `import { g } from "${HERE}";\nconst spacer = { title: "spacer", gap: 4 };\nexport default ($) => g("d")\n  .body({ title: "page", body: [spacer, { note: "n", body: [spacer] }, spacer, { title: "own", gap: 8 }] });\n`;
  globalThis.__sharedKit = kitDir;
  const fn = (await import(`data:text/javascript;base64,${Buffer.from(TEXT).toString("base64")}`)).default;
  const built = run(fn);
  const A = "arg.d.body:0.body[0].gap";
  const over = run(fn, { args: { [A.slice(4)]: 9 } }).record.body.body;
  console.log("meaning 5. an override at the first of three addresses of one object gives gaps", [over[0].gap, over[1].body[0].gap, over[2].gap].join(", "), "(the record's places are apart)");
  const site = siteOf(built.record, A);
  const w = P.writeBack(TEXT, built.record, A, 9);
  console.log(`meaning 6. write-back at ${A}: site value ${site?.value}; ${w.ok ? "WRITTEN" : `${w.code} ${w.message}`}`);
  const w2 = P.writeBack(TEXT, built.record, "arg.d.body:0.body[3].gap", 9);
  console.log(`meaning 7. write-back at a literal beside it: ${w2.ok ? "written" : `${w2.code} ${w2.message}`}`);
}

const direct = (shapes, top, v) => { const o = K.found(); K.matchShape(top, v, [0], o, undefined, K.envOf(shapes)); return o; };

if (want("reuse")) {
  // GvlgFe 1: one leaf object used twice at the bottom of a chain under a oneOf of names that share a key
  for (const n of ns([8, 9, 10, 11])) {
    const leaf = {};
    const [a, ta] = timed(() => direct(OUTLINE, "block", nested(n, { body: [leaf, leaf] })).errors.length);
    const [b, tb] = timed(() => direct(OUTLINE, "block", nested(n, { body: [{}, {}] })).errors.length);
    console.log(`reuse. ${n} deep: one leaf used twice ${ta} ms (${a} errors); two fresh leaves ${tb} ms (${b} errors)`);
  }
}

if (want("ring")) {
  // GvlgFe 2: a netlist's stages in a ring of k shapes, and one stage wired to itself twice
  for (const k of ns([8, 12, 16, 18])) {
    const ring = Object.fromEntries(Array.from({ length: k }, (_, i) => [`stage${i}`, { "a?": `stage${(i + 1) % k}`, "b?": `stage${(i + 1) % k}` }]));
    const v = {}; v.a = v; v.b = v;
    const [o, t] = timed(() => direct(ring, "stage0", v));
    console.log(`ring. ${k} shapes, v.a = v.b = v: ${typeof o === "string" ? o : `${o.errors.length} B004s`}, ${t} ms${typeof o === "string" ? "" : `; first: ${o.errors[0].message.slice(0, 110)}`}`);
  }
  // one name: found at the second meeting
  const one = { stage: { "a?": "stage", "b?": "stage" } };
  const v = {}; v.a = v; v.b = v;
  const o = direct(one, "stage", v);
  console.log(`ring. 1 shape, v.a = v.b = v: ${o.errors.length} B004s: ${o.errors.map((e) => e.message).join(" || ")}`);
}

if (want("dag")) {
  // eFQKDz a: an org chart in which every team holds the same team twice, n levels: n + 1 objects, 2^(n+1) - 1 places
  const ORG = { team: { "lead?": "string", "teams?": listOf("team") } };
  const g = defineGrammar(plain(), { root: "org", shapes: ORG, constructs: { org: { opens: [name()], slots: { top: { kind: "decl", args: [data("team")], once: true } } } } });
  for (const n of ns([14, 16, 18, 20])) {
    let v = { lead: "x" };
    for (let i = 0; i < n; i++) v = { teams: [v, v] };
    const [o, t] = timed(() => direct(ORG, "team", v));
    const [r, tb] = timed(() => JSON.stringify(g("o").top(v).build().top).length);
    console.log(`dag. ${n} levels (${n + 1} objects): ${typeof o === "string" ? o : `${o.nodes.length} nodes, ${o.errors.length} errors`}, ${t} ms; build: record of ${r} characters, ${tb} ms; heap ${Math.round(process.memoryUsage().heapUsed / 1e6)} MB`);
  }
}

if (want("inline")) {
  // GvlgFe 3: lists nested inline, no name on the way
  for (const n of ns([400, 513, 900, 1200, 2000, 5000])) {
    let shape = "number", value = 1;
    for (let i = 0; i < n; i++) { shape = listOf(shape); value = [value]; }
    let defined = "ok", checked = "-";
    try { const g = defineGrammar(plain(), { root: "doc", constructs: { doc: { opens: [name()], slots: { body: { kind: "decl", args: [data(shape)], once: true } } } } }); try { checked = `${g("d").body(value).check().map((d) => d.code).join(",") || "no"} diagnostics`; } catch (e) { checked = `THREW ${e?.name}`; } } catch (e) { defined = e?.diagnostics ? `refused ${e.diagnostics.map((d) => d.code)}` : `THREW ${e?.name}`; }
    const [o] = timed(() => direct({}, shape, value).errors.length);
    console.log(`inline. ${n} lists nested inline: defineGrammar ${defined}; .check() ${checked}; matchShape alone: ${typeof o === "string" ? o : `${o} errors`}`);
  }
  // the same depth of VALUE under one named list, which the ceilings do bound
  const g = defineGrammar(plain(), { root: "doc", shapes: { nest: listOf("nest") }, constructs: { doc: { opens: [name()], slots: { body: { kind: "decl", args: [data("nest")], once: true } } } } });
  let value = [];
  for (let i = 0; i < 5000; i++) value = [value];
  console.log("inline. 5000 lists under a named shape:", g("d").body(value).check().map((d) => d.message.slice(0, 80)).join(" || "));
}
```

## Appendix B: shared-proto-patch.py

```python
# Makes the prototype matcher of the shared-values draft from a copy of kit/define/shapes.js.
#   python3 shared-proto-patch.py <copy of kit>/define/shapes.js [--no-reuse] [--uniform] [--depth=N] [--nesting=N] [--values=N]
# --no-reuse: the same matcher with its memo never hit (the oracle). --uniform: every shape, named or not, is refused
# past NESTING_CEILING (GvlgFe 3). The ceilings can be lowered so that small generated values reach them.
import re, sys

path = sys.argv[1]
flags = sys.argv[2:]
opt = lambda name, dflt: next((f.split("=")[1] for f in flags if f.startswith(f"--{name}=")), dflt)
s = open(path).read()

def cut(text, start, end, new):
    a = text.index(start)
    b = text.index(end, a)
    return text[:a] + new + text[b:]

NEW_TYPES = r'''/** How many values one argument spells at most, counted as the tree it writes out: each object, list and leaf is one. */
export const VALUE_CEILING = __VALUES__;

/**
 * What one argument spells, before it is matched: `held`, the place where it comes round to a value it is inside;
 * else `count`, how many values its tree holds (stopped past `ceiling`). One object used in k places counts k times,
 * and is walked once: the count is kept per object. No recursion: a value may nest deeper than the stack.
 * @param {unknown} root @param {Array<string | number>} path @param {number} ceiling
 * @returns {{ held: Array<string | number>, of: Array<string | number> } | { count: number }}
 */
export function spelled(root, path, ceiling) {
  const holds = (/** @type {unknown} */ x) => Array.isArray(x) || isPlainObject(x);
  if (!holds(root)) return { count: 1 };
  /** @type {Map<unknown, number>} */
  const sizes = new Map();
  /** @type {Map<unknown, number>} */
  const inside = new Map();
  /** @type {Array<{ v: any, keys: Array<string | number>, i: number, sum: number }>} */
  const stack = [];
  const open = (/** @type {any} */ v) => { inside.set(v, stack.length); stack.push({ v, keys: Array.isArray(v) ? Array.from(v.keys()) : Object.keys(v), i: 0, sum: 1 }); };
  open(root);
  for (;;) {
    const top = stack[stack.length - 1];
    if (top.i === top.keys.length || top.sum > ceiling) {
      stack.pop();
      inside.delete(top.v);
      sizes.set(top.v, top.sum);
      if (!stack.length) return { count: top.sum };
      stack[stack.length - 1].sum += top.sum;
      continue;
    }
    const x = top.v[top.keys[top.i++]];
    if (!holds(x)) { top.sum++; continue; }
    const at = inside.get(x);
    if (at !== undefined) return { held: [...path, ...stack.map((f) => f.keys[f.i - 1])], of: [...path, ...stack.slice(0, at).map((f) => f.keys[f.i - 1])] };
    const known = sizes.get(x);
    if (known !== undefined) top.sum += known; else open(x);
  }
}

/**
 * What matching one named value asked of the names it is inside, gathered while it is matched, so that the match can
 * stand where they answer the same. Counts are as the match it was made under counts them.
 * @typedef {object} Asked
 * @property {Map<string, number>} most  per name, the deepest a value of it inside was found, and passed
 * @property {number} steps  the most shapes down that a value inside was found at, and passed
 * @property {Set<string>} refused  the names a value inside was refused as too deep under
 * @property {boolean} refusedSteps  whether a value inside was refused as past the nesting ceiling
 */

/**
 * A named value matched (`v`): what was found and made of it, and what its match asked (`Asked`, made relative:
 * `most` and `steps` count from the match's own, `exact` and `step` are the counts that a refusal inside spelled out).
 * @typedef {{ v: unknown, o: Found, value: unknown, most: Map<string, number>, steps: number, exact: Map<string, number>, step: number | undefined }} Matched
 */

/**
 * What a match carries down: the Grammar's named shapes (`shapes`); how many values of each name the match is inside
 * (`counts`); the names open on the value at this very place, innermost first (`open`: a name met again there is a
 * shape defineGrammar refuses, D036); each named value matched so far, by its name, place and the value itself
 * (`memo`); what the named value being matched has asked so far (`asked`); how many shapes down the match is and
 * whether its argument has been measured (`met`, one for the whole match); and `shallow`.
 * @typedef {{ shapes: Record<string, unknown>, counts: Map<string, number>, open: { name: string, at: number, up: any } | undefined, memo: Map<string, Matched[]>, asked: Asked | undefined, met: { steps: number, gated: boolean }, shallow: boolean }} Env
 */

/** A match's start, under a Grammar's named shapes. @param {Record<string, unknown>} [shapes] @returns {Env} */
export const envOf = (shapes) => ({ shapes: shapes ?? {}, counts: new Map(), open: undefined, memo: new Map(), asked: undefined, met: { steps: 0, gated: false }, shallow: false });

'''

NEW_NAMED = r'''/**
 * Whether a named value matched in one place of the Grammar would match the same here, `steps` shapes down: a value
 * that passed a depth still passes, and a refusal that spelled a count out sees the same count. Nothing else of where
 * a match stands can change it: the argument is a finite tree (`spelled`), so no value inside is one it is inside.
 * @param {Matched} m @param {Env} env @param {number} steps
 */
function stands(m, env, steps) {
  if (steps + m.steps > NESTING_CEILING) return false;
  if (m.step !== undefined && m.step !== steps) return false;
  for (const [name, more] of m.most) if ((env.counts.get(name) ?? 0) + more > limitOf(env.shapes[name]).limit) return false;
  for (const [name, count] of m.exact) if ((env.counts.get(name) ?? 0) !== count) return false;
  return true;
}

/**
 * Hands what a matched value asked on to the named value it was matched inside, counted from here.
 * @param {Matched} m @param {Env} env @param {number} steps
 */
function carry(m, env, steps) {
  const asked = env.asked;
  if (!asked) return;
  for (const [name, more] of m.most) asked.most.set(name, Math.max(asked.most.get(name) ?? 0, (env.counts.get(name) ?? 0) + more));
  asked.steps = Math.max(asked.steps, steps + m.steps);
  for (const name of m.exact.keys()) asked.refused.add(name);
  if (m.step !== undefined) asked.refusedSteps = true;
}

/**
 * Matches `v` against a named shape (prototype of the shared-values draft).
 * @param {string} name @param {unknown} v @param {Array<string | number>} path @param {Found} out @param {string | undefined} key @param {Env} env
 * @returns {unknown}
 */
function matchNamed(name, v, path, out, key, env) {
  if (env.shallow) return v;
  for (let o = env.open; o && o.at === path.length; o = o.up) if (o.name === name) throw new TypeError(`the shape ${name} is itself with nothing in between, which defineGrammar refuses (D036): these shapes were not checked`);
  const entry = env.shapes[name];
  const { limit, declared } = limitOf(entry);
  const deep = (env.counts.get(name) ?? 0) + 1;
  const steps = env.met.steps;
  const isObject = v !== null && typeof v === "object";
  const asked = env.asked;
  if (asked) {
    if (deep > limit) asked.refused.add(name);
    else {
      asked.most.set(name, Math.max(asked.most.get(name) ?? 0, deep));
      if (steps > NESTING_CEILING) asked.refusedSteps = true;
      else asked.steps = Math.max(asked.steps, steps);
    }
  }
  const mark = (/** @type {Found} */ o) => { for (const e of o.errors) if (e.shape === undefined) e.shape = name; };
  if (deep > limit || steps > NESTING_CEILING) {
    const o = found();
    matchShape(entry, v, path, o, key, { ...env, shallow: true });
    if (refusals(o).length) { mark(o); add(out.errors, o.errors); return v; }
    const kit = `the kit's limit of ${DEPTH_CEILING}`;
    const message = deep > limit ? `this ${name} is ${deep} deep, and ${an(name)} nests at most ${limit} (${limit === declared ? `depth: ${limit}` : kit})`
      : `this ${name} is ${steps} shapes down from its argument, and a value nests at most ${NESTING_CEILING} (the kit's limit for all shapes together: each name, object, list, record and oneOf on the way is one)`;
    const tip = deep > limit && limit === declared ? "move it up a level, or raise depth in the Grammar's shapes"
      : deep > limit ? `a value may not hold itself, and the kit takes at most ${DEPTH_CEILING} levels of one named shape: flatten it, or declare a part with a slot and name it`
      : `the kit takes at most ${DEPTH_CEILING} levels of one named shape and ${NESTING_CEILING} shapes of any kind on the way down: flatten it, or declare a part with a slot and name it`;
    out.errors.push({ code: "B004", path, message: `${where(path)}: ${message}`, tip, deep: true, shape: name });
    return v;
  }
  const id = `${name} ${key === undefined ? "" : JSON.stringify(key)} ${JSON.stringify(path)}`;
  let matches = env.memo.get(id);
  if (!matches) env.memo.set(id, matches = []);
  let hit = matches.find((m) => Object.is(m.v, v) && stands(m, env, steps));
  __NOREUSE__
  if (!hit) {
    const o = found();
    /** @type {Asked} */
    const mine = { most: new Map(), steps, refused: new Set(), refusedSteps: false };
    const value = matchShape(entry, v, path, o, key, { ...env, counts: new Map(env.counts).set(name, deep), asked: mine, open: { name, at: path.length, up: env.open } });
    mark(o);
    if (isObject && !o.nodes.some((n) => n.path.length === path.length)) o.nodes.unshift({ shape: name, path });
    hit = {
      v, o, value,
      most: new Map([...mine.most].map(([n, most]) => [n, most - (env.counts.get(n) ?? 0)])),
      steps: mine.steps - steps,
      exact: new Map([...mine.refused].map((n) => [n, env.counts.get(n) ?? 0])),
      step: mine.refusedSteps ? steps : undefined,
    };
    matches.push(hit);
  }
  carry(hit, env, steps);
  add(out.errors, hit.o.errors.map((e) => ({ ...e })));
  add(out.refs, hit.o.refs);
  add(out.lambdas, hit.o.lambdas);
  add(out.nodes, hit.o.nodes);
  return hit.value;
}

'''

s = cut(s, "/**\n * One named value the match is inside", "/**\n * Appends `from` to `to` one by one", NEW_TYPES.replace("__VALUES__", opt("values", "100000")))
s = cut(s, "/**\n * Whether a named value matched under one trail", "/**\n * Matches `v` against a shape, collecting", NEW_NAMED.replace("__NOREUSE__", "hit = undefined;" if "--no-reuse" in flags else ""))

GATE = r'''  if (!env.met.gated) {
    // once per argument, before anything of it is matched
    env.met.gated = true;
    const m = spelled(v, path, VALUE_CEILING);
    if ("held" in m) { out.errors.push({ code: "B004", path: m.held, message: `${where(m.held)}: this value is the one at ${where(m.of)}: it holds itself, so it has no end`, tip: "a value may not hold itself: write the part it repeats as its own value, or declare it with a slot and name it" }); return v; }
    if (m.count > VALUE_CEILING) { out.errors.push({ code: "B004", path, message: `${where(path)}: this value spells more than ${VALUE_CEILING} values, and an argument holds at most ${VALUE_CEILING} (an object used in several places counts once per place)`, tip: "pass less in one argument: declare the parts with a slot and name them" }); return v; }
  }
'''
anchor = "  // one more shape down, for as long as this call lasts (NESTING_CEILING)\n"
assert anchor in s
s = s.replace(anchor, GATE + anchor)

if "--uniform" in flags:
    a = "      if (Object.hasOwn(env.shapes, shape)) return matchNamed(shape, v, path, out, key, env);\n"
    assert a in s
    # a name is asked in matchNamed, which says it of the value under its name; every other shape is asked here
    s = s.replace("    if (typeof shape === \"string\") {\n" + a, "    if (typeof shape === \"string\" && Object.hasOwn(env.shapes, shape)) return matchNamed(shape, v, path, out, key, env);\n    if (!env.shallow) {\n      if (env.asked) { if (env.met.steps > NESTING_CEILING) env.asked.refusedSteps = true; else env.asked.steps = Math.max(env.asked.steps, env.met.steps); }\n      if (env.met.steps > NESTING_CEILING) return fail(`this value is ${env.met.steps} shapes down from its argument, and a value nests at most ${NESTING_CEILING} (the kit's limit for all shapes together: each name, object, list, record and oneOf on the way is one)`, \"flatten it, or declare a part with a slot and name it\");\n    }\n    if (typeof shape === \"string\") {\n")

# the trail is gone: "inside a named shape" is asked of what the match carries
assert "|| env.trail.length)" in s
s = s.replace("|| env.trail.length)", "|| env.asked !== undefined)")
assert "trail" not in s.split("export function spelled")[1].replace("the trail", ""), "the prototype still reads the trail"
s = s.replace("export const DEPTH_CEILING = 64;", f"export const DEPTH_CEILING = {opt('depth', '64')};")
s = s.replace("export const NESTING_CEILING = 512;", f"export const NESTING_CEILING = {opt('nesting', '512')};")
open(path, "w").write(s)
print("patched", path, flags)
```

## Appendix C: shared-ring.mjs

```js
// The verifier's hang (shapes-verify-3): one shared object under names that are each other. Which part of it hangs?
//   node shared-ring.mjs <kit dir> <case> [seconds=10]     cases: define, shared, fresh, leaf, leaf-object
// Each case runs in a child process that is killed after [seconds]: a kill is printed as DOES NOT END.
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";

const [kitDir, which, seconds = "10", child] = process.argv.slice(2);
if (!child) {
  const r = spawnSync(process.execPath, ["--max-old-space-size=1000", process.argv[1], kitDir, which, seconds, "child"], { encoding: "utf8", timeout: Number(seconds) * 1000 });
  console.log(`${which}: ${r.error?.code === "ETIMEDOUT" || r.signal ? `DOES NOT END (killed after ${seconds} s)` : r.status ? `died: ${(r.stderr.match(/(FATAL ERROR[^\n]*|\w*Error: [^\n]*)/) ?? ["?"])[0].slice(0, 160)}` : r.stdout.trim()}`);
  process.exit(0);
}
const at = (f) => pathToFileURL(resolve(kitDir, f)).href;
const K = { ...(await import(at("define/index.js"))), ...(await import(at("define/shapes.js"))) };
const { oneOf, recordOf, defineDialect, defineGrammar, name, data } = K;
const shapes = { net: oneOf("net", "wire", recordOf("part"), "string"), wire: "net", part: { "a?": "wire", "b?": "part", "n?": "number" } };
const match = (top, v) => { const t = performance.now(); const o = K.found(); K.matchShape(top, v, [0], o, undefined, K.envOf(shapes)); return `${o.errors.length} errors in ${Math.round(performance.now() - t)} ms: ${o.errors.slice(0, 2).map((e) => e.message).join(" || ").slice(0, 260)}`; };
const pins = { a: 1, b: 1 };
const cases = {
  // do these shapes pass defineGrammar?
  define: () => { try { defineGrammar(defineDialect({ name: "plain" }), { root: "board", shapes, constructs: { board: { opens: [name()], slots: { place: { kind: "decl", args: [data("part")] } } } } }); return "defineGrammar takes these shapes"; } catch (e) { return `defineGrammar refuses: ${(e.diagnostics ?? []).map((d) => `${d.code} ${d.path.at(-1)}`).join(", ") || e}`; } },
  shared: () => match("part", { a: pins, b: pins }),
  fresh: () => match("part", { a: { a: 1, b: 1 }, b: { a: 1, b: 1 } }),
  // no object is shared here, and nothing is nested: one number, and one small object, under the names that are each other
  leaf: () => match("wire", 1),
  "leaf-object": () => match("wire", { a: 1 }),
};
console.log(cases[which]());
```

## Appendix D: shared-mk.sh

```sh
#!/bin/sh
# Makes the kits the shared-values draft compares, in this folder: sh shared-mk.sh <repo root>
#   shared-proto         the prototype matcher (gate before the match; no trail, no met.twice)
#   shared-proto-nr      the same with its memo never hit: the oracle
#   shared-low, -low-nr  both with ceilings of 3 (one name), 12 (shapes) and 60 (values), so small values reach them
#   shared-uni, -uni-nr  the low pair with every shape refused past the nesting ceiling (GvlgFe 3)
#   shared-today-nr      the kit as it is with its memo never hit: what matching means today
set -e
REPO="$1"
[ -n "$REPO" ] || { echo "usage: shared-mk.sh <repo root>"; exit 2; }
HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE"
for k in shared-proto shared-proto-nr shared-low shared-low-nr shared-uni shared-uni-nr shared-today-nr; do rm -rf "$k"; mkdir -p "$k"; cp -R "$REPO/kit" "$k/kit"; done
python3 shared-proto-patch.py shared-proto/kit/define/shapes.js
python3 shared-proto-patch.py shared-proto-nr/kit/define/shapes.js --no-reuse
python3 shared-proto-patch.py shared-low/kit/define/shapes.js --depth=3 --nesting=12 --values=60
python3 shared-proto-patch.py shared-low-nr/kit/define/shapes.js --depth=3 --nesting=12 --values=60 --no-reuse
python3 shared-proto-patch.py shared-uni/kit/define/shapes.js --depth=3 --nesting=12 --values=60 --uniform
python3 shared-proto-patch.py shared-uni-nr/kit/define/shapes.js --depth=3 --nesting=12 --values=60 --uniform --no-reuse
sed -i '' 's|^  if (!hit) {|  hit = undefined; if (!hit) {|' shared-today-nr/kit/define/shapes.js
grep -q 'hit = undefined; if (!hit) {' shared-today-nr/kit/define/shapes.js
echo made
```

## Appendix E: shared-verify.sh

```sh
#!/bin/sh
# The prototype against its oracles, after shared-mk.sh: sh shared-verify.sh [seeds="1 2 3"] [grammars=400] [values=40]
# Each line is shared-compare.mjs's tally (a copy of local/shapes-review/rs-compare.mjs) for one seed.
HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE"
SEEDS="${1:-1 2 3}"
G="${2:-400}"
V="${3:-40}"
run() { MAX_BUDGET=4 CLASSIFY=1 node shared-compare.mjs "$1/kit" "$2/kit" "$3" "$G" "$V" | tail -4 | cut -c1-420; }
echo "== 1. the prototype with its memo off against the prototype"
for s in $SEEDS; do run shared-proto-nr shared-proto "$s"; done
echo "== 2. the same, ceilings of 3, 12 and 60 values"
for s in $SEEDS; do run shared-low-nr shared-low "$s"; done
echo "== 3. the same, every shape refused past the nesting ceiling"
for s in $SEEDS; do run shared-uni-nr shared-uni "$s"; done
echo "== 4. the kit as it is with its memo off against the prototype (differences expected: values that hold themselves, and Grammars defineGrammar refuses)"
for s in $SEEDS; do run shared-today-nr shared-proto "$s"; done
```

## Appendix F: shared-mutants.sh

```sh
#!/bin/sh
# Does the comparison see a wrong prototype? Each mutant drops one thing; the prototype with its memo off must differ.
# After shared-mk.sh: sh shared-mutants.sh [seeds="1 2 3"]
HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE"
SEEDS="${1:-1 2 3}"
mutant() { # <what> <base kit> <oracle kit> <python replace: old> <new>
  rm -rf shared-mutant; cp -R "$2" shared-mutant
  python3 - "$4" "$5" <<'EOF'
import sys
p = "shared-mutant/kit/define/shapes.js"
s = open(p).read()
old, new = sys.argv[1], sys.argv[2]
if old not in s: print("STALE"); sys.exit(0)
open(p, "w").write(s.replace(old, new))
EOF
  total=0
  for seed in $SEEDS; do
    n=$(MAX_BUDGET=4 node shared-compare.mjs "$3/kit" shared-mutant/kit "$seed" 300 30 | grep "^seed" | sed 's/.* \([0-9]*\) differ$/\1/')
    total=$((total + n))
  done
  if [ "$total" -gt 0 ]; then echo "seen ($total values differ): $1"; else echo "MISSED: $1"; fi
  rm -rf shared-mutant
}
mutant "a match that passed the nesting ceiling is reused where it would not pass" shared-low shared-low-nr "if (steps + m.steps > NESTING_CEILING) return false;" ";"
mutant "a refusal at the nesting ceiling is reused another number of shapes down" shared-low shared-low-nr "if (m.step !== undefined && m.step !== steps) return false;" ";"
mutant "a match that passed its depth is reused where it would not pass" shared-low shared-low-nr "if ((env.counts.get(name) ?? 0) + more > limitOf(env.shapes[name]).limit) return false;" ";"
mutant "a refusal that spelled a depth out is reused under another count" shared-low shared-low-nr "if ((env.counts.get(name) ?? 0) !== count) return false;" ";"
mutant "the memo does not tell two values at one place apart" shared-low shared-low-nr "Object.is(m.v, v) && " ""
mutant "the gate lets a value past its count" shared-low shared-low-nr "if (m.count > VALUE_CEILING) {" "if (false) {"
mutant "the gate counts an object used twice once" shared-low shared-low-nr "if (known !== undefined) top.sum += known; else open(x);" "if (known === undefined) open(x);"
mutant "what a shape with no name asked of the nesting ceiling is not kept (uniform rule)" shared-uni shared-uni-nr "if (env.asked) { if (env.met.steps > NESTING_CEILING) env.asked.refusedSteps = true; else env.asked.steps = Math.max(env.asked.steps, env.met.steps); }" ""
```

## Appendix G: shared-measure-patch.py

```python
# Instruments a copy of kit/define/shapes.js (the kit as it is) to record what each test process asks of the budgets:
# per argument matched, how many values it spells (objects, lists and leaves; one object in k places counts k), and
# over the process, the most shapes down any value was matched at, the most levels of one name, and the most shapes
# spent per level of the value. Each process appends one JSON line to $SHARED_MEASURE when it exits.
#   python3 shared-measure-patch.py <copy of repo>/kit/define/shapes.js
import sys
path = sys.argv[1]
s = open(path).read()

HEAD = r'''
const __M = (() => {
  const g = /** @type {any} */ (globalThis);
  if (g.__sharedM) return g.__sharedM;
  const m = g.__sharedM = { roots: 0, containers: 0, maxCount: 0, maxSteps: 0, stepsAtLevels: 0, maxDeep: 0, maxPerLevel: 0, perLevelAt: "", maxLevels: 0, over100: 0, over1000: 0 };
  const p = g.process;
  if (p?.env?.SHARED_MEASURE) p.on("exit", () => { try { p.getBuiltinModule("node:fs").appendFileSync(p.env.SHARED_MEASURE, JSON.stringify({ file: String(p.argv[1] ?? "").replace(/^.*\/shared-full\//, ""), ...m }) + "\n"); } catch {} });
  return m;
})();
/** The values a tree spells, one object in k places counted k times; -1 when it holds itself. @param {unknown} root */
function __count(root) {
  const holds = (/** @type {unknown} */ x) => Array.isArray(x) || isPlainObject(x);
  if (!holds(root)) return 1;
  const sizes = new Map(), inside = new Set();
  /** @type {Array<{ v: any, keys: any[], i: number, sum: number }>} */
  const stack = [];
  const open = (/** @type {any} */ v) => { inside.add(v); stack.push({ v, keys: Array.isArray(v) ? Array.from(v.keys()) : Object.keys(v), i: 0, sum: 1 }); if (stack.length > __M.maxLevels) __M.maxLevels = stack.length; };
  open(root);
  for (;;) {
    const top = stack[stack.length - 1];
    if (top.i === top.keys.length) { stack.pop(); inside.delete(top.v); sizes.set(top.v, top.sum); if (!stack.length) return top.sum; stack[stack.length - 1].sum += top.sum; continue; }
    const x = top.v[top.keys[top.i++]];
    if (!holds(x)) { top.sum++; continue; }
    if (inside.has(x)) return -1;
    const known = sizes.get(x);
    if (known !== undefined) top.sum += known; else open(x);
  }
}
'''
a = "/**\n * @typedef {object} Found"
assert a in s
s = s.replace(a, HEAD + a, 1)

b = "  env.met.steps++;\n"
assert b in s
s = s.replace(b, b + r'''  if (env.met.steps === 1 && !env.shallow) { __M.roots++; const c = __count(v); if (c > __M.maxCount) __M.maxCount = c; if (c > 100) __M.over100++; if (c > 1000) __M.over1000++; }
  if (!env.shallow && out.errors.length === 0) {
    if (env.met.steps > __M.maxSteps) { __M.maxSteps = env.met.steps; __M.stepsAtLevels = path.length; }
    if (path.length >= 3 && env.met.steps / path.length > __M.maxPerLevel) { __M.maxPerLevel = env.met.steps / path.length; __M.perLevelAt = `${env.met.steps} shapes at ${path.length} levels`; }
  }
''', 1)
c = "  const steps = env.met.steps;\n  const isObject = v !== null && typeof v === \"object\";\n"
assert c in s
s = s.replace(c, c + "  if (deep <= limit && deep > __M.maxDeep) __M.maxDeep = deep;\n", 1)
open(path, "w").write(s)
print("instrumented", path)
```

Not reproduced here, and still in the scratchpad: shared-outline-fixture.mjs (the outline Grammar as a module, 12 lines), shared-compare.mjs (a copy of local/shapes-review/rs-compare.mjs with a CLASSIFY switch that sorts each difference into holdsItself, refusedGrammar or other), shared-run.sh, shared-full.sh, shared-suite.sh and shared-measure-report.mjs.
