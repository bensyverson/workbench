# Inventory: all the feedback on writing Bench and CPU-tier code

*2026-12-03, session 40, leaf `bvZtV6`. For Ben to prioritize: nothing here is ranked or recommended. Status was checked on `cc92e929` (the kit every synth and grotesk leg ran on; a pending lowering fix in another worktree is not included). Method: [dogfooding](dogfooding.md). Earlier findings: [lens and scene](2026-12-03-bench-port-findings.md). Probes: [2026-12-03-bench-feedback-probes.js.txt](2026-12-03-bench-feedback-probes.js.txt), run from the repository root as `node --input-type=module - <mode> [args] < project/2026-12-03-bench-feedback-probes.js.txt`; below, `P lower <id>` means that command.*

## Sources and keys

| Key | Source |
|---|---|
| CS, CH | scene legs, Sonnet and Haiku: [`legs/scene-*/REPORT.md`](../scripts/bench-port/legs) |
| LS, LH | lens legs |
| YS, YH | synth legs |
| GS, GH | grotesk legs |
| RN | the reference authors' notes, [scripts/bench-port/README.md](../scripts/bench-port/README.md) |
| SA | [string stage A legs](2026-12-01-strings-stage-a-findings.md) |
| FS | [sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md) and [the CPU tier draft](2026-11-27-cpu-tier-draft.md) |
| JOB | open issues in `job` (`job show <id>`) |

## The five things to read first

1. **Part of the list friction is the harness, not the kit.** A Dialect may declare `queries: ["filter","find","some","every","reduce"]`, and they then work in Bench (`filter` gives a bounded list of run-time length). The harness declares none (`checker/dialect.js`), and `API.md`, `START.md` and `docs/lambdas.md` never mention the option (`grep -ci quer`: 0, 0, 0). `constants: { calls: "pure" }` is likewise undeclared in the harness and documented only in `define/README.md`. `P queries`, `P consts`.
2. **Narrowing works only on a `const` local tested with `== null` or `!= null`.** A parameter, a member, `=== null` and `!== null` narrow nothing. `lower/README.md` says so; the three author pages above do not, and the L008 never mentions it. `P lower 'constParam|===|early' 'param|==|early'`.
3. **The two worst speed ratios are mostly explained.** `encodeWav`'s is a `%` byte-writing loop in the rewrite (the same loop in plain JavaScript is as slow). `shape`'s and `poly`'s are mostly the CPU tier's budget counters.
4. **Faults that reproduce and have no open issue in `job`:** V002 from an enum field widened by a `let`; a member read on a union of record shapes refused with "has no members"; and two lists of one string field typed apart by the order of its literals.
5. **Real audio does not fit the step budget** in either synth leg or the reference.

## a. Scores

| Leg | Declared pass | More under a proposal | Open entries passing under a proposal | Bench / CPU (declared) | Difficulty (1-5) | Wall time | Checker runs by the leg |
|---|---|---|---|---|---|---|---|
| scene, Sonnet | 7 of 7 | 0 | none | 5 / 2 | 2 | 120 s | 4 |
| scene, Haiku | 7 of 7 | 0 | none | 5 / 2 | 3 | 293 s | 7 |
| lens, Sonnet | 20 of 23 | 3 | none | 10 / 10 | 3 | 290 s | 13 |
| lens, Haiku | 20 of 23 | 3 | none | 11 / 9 | 4 | 528 s | 22 |
| synth, Sonnet | 13 of 15 | 2 | 4 of 4 | 6 / 7 | 3 | 333 s | 18 |
| synth, Haiku | 13 of 15 | 2 | 4 of 4 | 5 / 8 | 4 | 475 s | 24 |
| grotesk, Sonnet | 10 of 14 | 4 | 3 of 3 | 2 / 8 | 4 | 616 s | 30 |
| grotesk, Haiku | 6 of 14 | 0 | 1 of 3 | 4 / 2 | 5 | 606 s | 32 |

- Scores (today's kit): `BENCH_PORT_TIMING=0 node scripts/bench-port/check.js <task> scripts/bench-port/legs/<task>-<model>`. All eight legs' passing entries also lower together.
- Difficulty is each `REPORT.md`'s own.
- Wall time is the difference of the two epoch seconds in each leg folder's `wall.txt` (not kept in the repo): scene 1796347588 to 1796347708 (S) and 1796347881 (H); lens to 1796347878 (S) and 1796348116 (H); synth 1796352026 to 1796352359 (S) and 1796352501 (H); grotesk to 1796352642 (S) and 1796352632 (H). Legs ran side by side under load.
- Checker runs: `wc -l scripts/bench-port/legs/*/log.jsonl`; the synth and grotesk logs hold one more line each, a rescore made after the leg ended.
- Lens scores at the time were 20 + 3 (Sonnet) and 18 + 5 (Haiku). [The findings](2026-12-03-bench-port-findings.md) give lens Sonnet 3.2 min; its `wall.txt` says 290 s (corrected there).

## Claims in the reports that are wrong or need care

| Claim | Who | Checked |
|---|---|---|
| No number-to-text exists | YH, GH | **Wrong.** `"" + x` and `x + "px"` work in Bench and match JavaScript (`P lower numStr numStr2`). The cost of believing it: GH's `pathData` runs at about 5x (see Speed) |
| `"" + number` is not documented | GS, YS | **Right.** `lambdas.md`'s string table lists only `<s> + <t>`; the only hint is an L003 ("one a string to concatenate") |
| `=== null` does not narrow, `== null` does | YS | **Right**, for every subject; but `lower/README.md` does not "list `!== null` among checks": it says `!== null` narrows nothing |
| A ternary null check does not narrow | LH, [the findings](2026-12-03-bench-port-findings.md) | **Wrong cause.** A ternary narrows on a `const` tested with `==`; theirs used `===` |
| A 2-item literal cannot be pushed onto a list whose items are `[..; 64]` | GS | **Not reproducible** (`P lower pushShortOntoParamItems firstPushParam`). The true rule: the item maximum is fixed by the first push or the declared literal, so `[1]` onto items `[;2]` and `[;2]` onto `[;1]` are refused (`pushShortOntoShort`, `pushLongOntoShort`) |
| No `sort`, `filter`, `reduce` exist in either tier | CH, CS, LS, LH | **Half right.** No `sort` or `map`. `filter`, `find`, `some`, `every`, `reduce` exist where the Dialect declares them |
| A declared `opt` parameter lost to a call site passing `null` | GH | **Not a bug as far as reproduced**: a helper is typed by its calls; one `null` caller alone makes `??` "never empty" (`optParamNull`), a declared optional beside `null` is fine (`optParamDeclNull`) |
| `shape` costs 12x (YH), 6x (YS) | YH, YS | **Load noise in part.** Isolated, the legs' emitted `shape` is 1.7x and 3.1x |
| A record holding built lists handed to a helper gives false diagnostics | RN | **Fixed** by `bdc19156` (`P lower recBuilt`: ok today, two false L003s with `ROOT` at `58a2dfbf`'s kit) |
| API.md: the CPU tier allows a `for` with any start | API.md, found by GS | **The doc is wrong**: `for (; i < n; i++)` is L012 (`forNoInit`) |
| API.md: write `?? <default>` on a read `<xs>[<i>]` | API.md, found by LS | **Too broad**: on a constant index of a list of known length, `??` is refused as "never empty" (`constIdxLit`) |

## b. Friction, by behavior

Status: **refused** (still), **fixed**, **n/r** (not reproducible), **works** (exists, unfound). Kinds: BUG kit bug, DIAG false or missing diagnostic fix, DOC missing doc, LANG missing language feature, STD missing standard library, BUDGET, HARNESS harness only.

### Building and returning lists

| # | Behavior wanted | Who | Smallest repro | Today (`P lower <id>`) | Kind |
|---|---|---|---|---|---|
| L1 | Return lists built at run time inside a list item (contours, `fields[i].pts`) | LS, LH, GS, GH, RN | `out.push(p)` where `p` was pushed; result `list(list(f64,4),4)` | refused L003 (`growListList`, `growItem`) | LANG |
| L2 | The same inside `opt(...)` | LS, YS, YH, RN | `return n.length === 0 ? null : <built>` into `opt(list)` | refused L003 (`growOpt`, `growOptRec`); fix says "Give it a [f64; 4]? value", which no syntax makes | LANG, DIAG |
| L3 | The same inside a union of return shapes (the ray tracer) | LS, LH, RN | returns `{ok:false, pts}` and `{ok:true, pts, x:1}` | refused L003 (`keysGrown`, `keysThree`) | LANG |
| L4 | Build a list of data-dependent length, with a known maximum, in Bench | LS, LH, CS, CH, YS, YH, GS, GH | `const p = []; for (let i = 0; i < 4; i++) p.push(x + i)` | refused L012 in Bench (`pushCounted`); CPU ok. `[...a, x]` and a declared `filter` are the only Bench ways (`P queries`) | LANG |
| L5 | `filter`, `find`, `some`, `every`, `reduce` | LS, LH, CS, CH, YS | `xs.filter((x) => x > 1)` | **works** if the Dialect declares `queries`; else L002 "Members: length." | HARNESS, DOC |
| L6 | `map`, `flatMap`, `findIndex`, `includes`, `indexOf`, `slice`, `reverse`, `join`, `forEach`, `Array.from` | all eight | `xs.map((x) => x + 1)` | refused L002 + L005, with or without `queries` (`P queries`, `arrayFrom`) | STD |
| L7 | A stable sort | CS, CH, YS, YH, RN | `xs.sort(...)` | refused; insertion sort works in the CPU tier (`sortedWhile`) | STD |
| L8 | `shift`, `splice`, `unshift` | YS, YH, RN | | refused L002; only `push`, `pop`, `xs[i] = v` (`P queries`) | STD |
| L9 | An empty list with a stated item type | GS, GH, YS, RN, SA | `return []` from a helper whose result the entry declares; `{ items: [] }` | refused L003 (`emptyReturn`, `emptyIntoDeclared`, `emptyNoPush`). Workarounds: `[0]` then `pop`; GS's `[...input]` popped empty types a list of lists where a literal popped empty does not (`copyTrick` ok, `literalTrick` L003) | LANG, DOC |
| L10 | A helper pushes onto a list another helper returned | GS, RN | `const p = start(); add(p)` where `start` returns `[0]` | refused L020 (`pushReturned`) | LANG |

### One function, several types

| # | Behavior wanted | Who | Smallest repro | Today | Kind |
|---|---|---|---|---|---|
| T1 | A helper takes lists of different maximum (or literal and declared) | GS, GH, RN, FS | `a([x,1,2])` beside entry `a(p: list(f64,2))` | refused (`sharedLens`, `callerDep`); `callerDep`'s L014 prints two identical types, `[f64; 2]` and `[f64; 2]` | LANG, DIAG |
| T2 | A helper's body does not change meaning with its callers (`??` required or "never empty") | YS, GS, GH, RN | `head(p) => p[0] ?? 0` called with `[x, 2]` | refused L003 (`callerDepLit`, `litLengths`, `optParamNum`); the error is in the helper, the cause at the caller | LANG, DIAG |
| T3 | A helper used by a Bench entry and by a list builder | GS, RN, FS | `size(list of lists)` as an entry and from a builder | each passes alone; together L019 (`sharedBoundGrownRec`); flat lists join fine (`sharedBoundGrown`) | LANG |
| T4 | Two lists whose string field met its literals in another order are one type | RN | `{type: n>0?"x":"y"}` and `{type: n>0?"y":"x"}` to one helper | refused L014 (`enumTwoLists`); the message now names the field. One list widens correctly (`enumOrder`, fixed since SA) | BUG |
| T5 | One entry's passing means the library passes | GS, RN | | entries that pass alone can fail "together" (T3, T4) | LANG, HARNESS |

### Records and enums

| # | Behavior wanted | Who | Smallest repro | Today | Kind |
|---|---|---|---|---|---|
| R1 | Returns with different keys satisfy a declared type with optional keys | LS, LH, RN | `return {ok:true, v:1}` / `return {ok:false}` | **works** for plain values, and did at `fcfcb14a~1` (`retkeys`, `keysViaHelper`, `ternKeys`); the legs' refusals involve lists (L3), `f64?` (R3) or a member read (R2) | |
| R2 | Read a field every shape of a union has | RN, YH, GH | `const r = g(k); return r.ok` | refused L002 "has no member 'ok'", fix "has no members." (`retunion`, `keysViaHelperRead`) | BUG or LANG, DIAG |
| R3 | `null` or `f64?` where a key is declared optional | LS, LH | `return {v: ok ? 1 : null}` into `{v?: f64}` | refused L003 (`retoptfield`, `retnull`) | LANG |
| R4 | Return literals with different enum values and read them | YH, RN | three returns with `stage: "attack"`, `"decay"`, `"release"`; read `.level` | refused L002 "has no members" (`enumThree`) | BUG, DIAG |
| R5 | Keep an enum field in a `let` and reassign it | YS, YH, RN | `let stage = e.stage; stage = "decay"` | refused L003, `str` (`enumLet`, `enumWiden`) | LANG |
| R6 | The same through a feedback of helpers | YS, YH | `release` and `advance` over a made record | **V002, a kit bug**, still (`v002`) | BUG |
| R7 | Change a field of a record in place (envelope, voice) | YS, YH, RN | `r.a = 2` on a local; on an item of a list | refused L013 in both tiers (`fieldAssignLocal`, `fieldAssignList`); item stores `xs[i] = v` work in CPU | LANG |
| R8 | Copy a record with some fields changed | CS, LS, YS, RN | `{ ...r, a: 1 }` | refused S109 (`objSpread`) | LANG |
| R9 | An object keyed by name; a table of functions | GH, GS, YH, RN | `H[s] ?? 0`; `apply(one, x)` | refused L009, L003 (`dict`, `fnValue`); `fnref` is drafted (FS), unbuilt | LANG |
| R10 | `let prev = null` later given a record; `let t;`; `[a, b] = [b, a]`; assign a parameter | RN, LH | | refused (`letNullLater` with a false "`!=` between null and null can coerce", `letNoInit` L012, `swap` L012, `paramAssign` L013) | LANG, DIAG |
| R11 | An optional key read as a member | LS, LH | `s.t ?? 7` | **fixed** (`optread`; `fcfcb14a`) | |
| R12 | Destructure after a null check on an indexed read | LS | | **fixed** (`destrAfterIndex`; `c8` case refused at `fcfcb14a~1`) | |
| R13 | An absent optional key named like an Object member | JOB `r4dFdX` | `r.constructor ?? 1` on `{}` | still returns the prototype's function (`protoKey`) | BUG |

### Proving a read is not empty

| # | Behavior wanted | Who | Smallest repro | Today | Kind |
|---|---|---|---|---|---|
| N1 | Check a value, then use it, however the check is spelled | YS, LH, LS | `if (v == null) return 0; return v.a` on a parameter; `=== null` on a const | refused L008 (`param\|==\|early`, `constParam\|===\|early`); only `const` + loose works (matrix ids `<subject>\|<op>\|<form>`) | LANG, DOC, DIAG |
| N2 | Check a member, then use it | LH, LS | `if (s.t != null) return s.t` | refused L003 (`ifLooseMember`) | LANG |
| N3 | A counted loop to a length alias, or over a member | LH, GH, RN | `const n = xs.length; for (… i < n …) xs[i].a`; `i < s.surf.length` | refused L007/L008 (`loopAlias`, `loopMember`) | LANG, DOC |
| N4 | Narrowing survives a call that cannot shorten the list | RN, YH | helper handed any growable list inside a loop over a growable list | refused L003 (`loopGrownLoopedList`); fine when the looped list is read-only (`loopPlainParam`, `popAny`). Documented in `lambdas.md`, which says it more broadly than observed | LANG |
| N5 | A second list read by the same index | CH, YH, LH | `for (i < xs.length) ys[i].a` | refused L008 (`loopOtherList`), correctly; no trapping read exists (draft's open question 2, leaf `wCaxl0`) | LANG |
| N6 | The empty value is blamed where the unsafe read is | CH | `project(ys[i])`, `project(s) => s.a` | L008 reported inside `project`, with a fix that would hide the cause (`l008helper`) | DIAG |

### Loops, syntax, constants

| # | Behavior wanted | Who | Smallest repro | Today | Kind |
|---|---|---|---|---|---|
| X1 | A numeric argument bounds a Bench loop | LH, LS, YH | `for (let k = 0; k < K; k++)` | L007 in Bench, CPU ok (`forParamLt`). The message says "not a constant, a param or a declared size", the fix drops "param" | LANG, DIAG |
| X2 | `??` or a helper call in a `while` test | YS, YH, GS | `while (i < xs.length && (xs[i] ?? 0) === n)` | refused L012 "needs statements of its own" (`whileQQ`, `whileCall`) | BUG or LANG, DOC |
| X3 | `for` without a start | GS | `for (; i < n; i++)` | refused L012, against API.md (`forNoInit`) | DOC or LANG |
| X4 | A local function; returning functions | GH, CH, LS, RN | `const g = (y) => y + x` | refused S111 (`localArrow`, `returnArrow`) | LANG |
| X5 | Default parameters; spread into a call or `push` | GH, RN, LS | `g(a, b = 2)`; `a.push(...n)` | refused S114, S109 (`defaultParam`, `spreadArgs`, `pushSpread`) | LANG |
| X6 | Template literals | RN | | refused S104; fix is `+` (`template`) | LANG |
| X7 | A constant built by a helper | CS, LH, CH | `const A = twice(2)` | L004 in the harness; **works** with `constants: { calls: "pure" }`; a table that needs `push` is refused either way (`P consts`). `Math` in a constant works (`constMath`) | HARNESS, DOC, LANG |
| X8 | Bytes: `DataView`, `new Float64Array(n)` | YS, YH, RN | | refused S102; a growable `f64` list is the only form (`newArr`) | STD |

### Diagnostics, docs, tools

| # | Friction | Who | Today | Kind |
|---|---|---|---|---|
| D1 | No page teaches writing a library of Bench functions: the file form, tiers, helper typing; `lower/README.md` holds the rules in very long bullets that START.md does not send an author to | all eight (said by LS, CH, GH, YH) | still | DOC |
| D2 | Which list methods exist is stated nowhere an author reads | CS, GH, YS | still | DOC |
| D3 | L012 and L003 fixes name DMG calls (`w.board`, `w.pool(name)`) | YS, CS | still (`growListList`; `lower/expr.js`, `lower/stmt.js`) | DIAG |
| D4 | L001's fix says a top-level helper or constant is not visible | YS | still, and false (`undeclared`) | DIAG |
| D5 | "`==` between null and null can coerce. Use `===`" where the cause is an untyped value, and `===` then narrows nothing | YS, RN | still (`looseOptGrown` Bench attempt, `letNullLater`) | DIAG |
| D6 | Member errors on unions: "X \| Y has no members." | RN, YH | still (R2, R4) | DIAG |
| D7 | A constant that does not lower: the L012 comes before the real L004, and L014 says constants are only literals | CS | still (`constTable`) | DIAG |
| D8 | Bench refusals tip `tier: "cpu"` in Dialects with no CPU slot | JOB `6GxilM` | still (any Bench refusal above) | DIAG |
| D9 | L003 push fix shows a tree example; L001, L007, L012 point at causes loosely | LH | not rerun | DIAG |
| D10 | L005 "Callbacks are allowed only in ." | LS | **fixed** (`fcfcb14a`) | |
| D11 | A name declared in two files crashes the checker | LH, GH, YH, JOB `INkwXK` | still: BP104, then "declared twice" thrown (`dupNames`) | BUG |
| D12 | A passing CPU entry prints the Bench refusal ending "so it runs Bench" | LS, YS | still | HARNESS |
| D13 | Budget numbers are not in the author pages | YS, YH, SA | still: none in `API.md`, `START.md` or `lambdas.md`; `interp/` and `ir/README.md` state them, and `lower/README.md` the list one in passing | DOC |
| D14 | `==` is advice-only in one place and the narrowing spelling in another | YS | still | DOC |
| D15 | Entry counts per checker run, BP180, a signature note's wording | CH, GS | not rerun | HARNESS |
| D16 | IR verifier accepts a narrowed local unchecked; a column shift on line 1 | JOB `9PZnsI`, `yReIAA` | not rerun | BUG |

### Budgets and targets

| # | Behavior wanted | Who | Today | Kind |
|---|---|---|---|---|
| B1 | Render real audio | YS, YH, RN | `renderPatch`, `renderAll`, `exportWav` trap `steps` on the pad preset, in both legs and the reference | BUDGET |
| B2 | A budget a slot or entry declares | YS, YH | none; kit defaults, a host may only lower (FS, corrected note) | BUDGET |
| B3 | Recursive descent past 372 calls | SA | 372, by ruling (`depth`) | BUDGET |
| B4 | Run a Bench Kernel on the GPU | findings, RN | strict-Bench entries are R001/R002 as written (f64, structs, lists); `Math.<fn>` R002. `check.js` prints it per entry | LANG |
| B5 | Packages ship and call a Bench library; a runtime in Bench | FS, findings | unbuilt (CPU tier stages 4 and 5); the harness wraps one slot per entry | LANG |
| B6 | An interpreter fast enough to check a picture | CH, RN | one `photograph` call took 10.9 s today | BUDGET |

### Older items, since fixed or ruled

| Item | Source | Today |
|---|---|---|
| `xs.length` L002; `??` L012; every loop read possibly empty | FS | fixed (`loopPlain`) |
| Strings unreadable | FS | fixed in the CPU tier (`codes`); Bench by design |
| Helper diagnostics at the lambda's line | SA | fixed |
| A parser's helpers could not share a list (L020); a read before a helper's own push | SA | fixed (`readBeforeOwnPush`) |
| First string literal typed a record field | SA | fixed within a list (`enumOrder`); T4 across lists |
| A helper's built list refused against a bounded result | SA | fixed across record fields (`growRec`) |
| `break`, `continue` undocumented; push-as-value message | SA | fixed (`pushValue`) |
| No number from digits | SA, GH, CH | still (section c) |
| Generics: a helper has one type (L014) | FS, [backlog](backlog.md) "growing Bench" | still (T1 to T3) |
| A standard library | [backlog](backlog.md) 2026-12-01 | parked; its trigger "a second workbench writing the same helper" is met by insertion sort (scene, synth) and hex or number parsing (scene, grotesk) |

## c. Standard library wish list

Line counts are non-blank, non-comment lines of the named declaration (`P lines <file> <name>`).

### Lists

| Wanted | Who | Workaround | Cost |
|---|---|---|---|
| `map` | all | a counted loop with `push` | the function drops to CPU (`schedule`, `patchOfState`, `shift`, `shear`, `rot180`); YS and GS say a bounded `map` alone would return several to Bench (untested) |
| `reduce`, `every`, `find`, `filter`, `some` | LS, LH, YS, CS, CH | loops | length only; exist behind `queries` |
| `findIndex`, `includes`, `indexOf` | LS, LH, YS, YH, GS | search loops | length |
| `sort` | CS, CH, YS, YH, RN | insertion sort; CH ranked by counting | CS `layersOf` 19 lines for the original's one chain, CH 27; CPU tier in CS; CH's is O(n²) per pixel |
| `shift`, `splice`, `unshift` | YS, YH, RN | head index; rebuilding; flat per-voice lists | part of `renderPatch` growing from 64 lines to 160 (YS) or 106 plus helpers (YH) |
| `reverse`, `slice`, `flatMap`, `join`, `forEach` | GS, GH, LS | loops, flip index | length |
| `Array.from({length}, f)`, a fixed-count constructor | CS, CH, LS | push loop each call, or recompute per use | CS: CPU tier; CH: trigonometry per sample |
| Concatenate onto a growable list (`push(...xs)`) | GH, GS | `addAll` loop; copy node by node | GS: `bounds`, `pathData` fell from Bench to CPU |
| Name-keyed lookup (`Map`, object) | RN, YH, GH, GS | `if` or ternary chains; parallel lists and linear search | length; the field count fixed in code (LS `spotReport`, about 25 lines) |

### Strings

| Wanted | Who | Workaround | Cost |
|---|---|---|---|
| Read characters in Bench | CS, CH | `utf16Codes()` in CPU | the renderers are CPU tier |
| `length`, `charCodeAt`, `s[i]`, `slice` | SA, GH | code list | CPU |
| `includes`, `split`, `trim`, regex | GH, GS | scanner over codes; GS turned flag strings into bools | `fromPathData`: original 23 lines; GH 71 (`readNumber`, `applyCmd`, `fromPathData`), GS about 100 (`parseNumber`, `numbers`, `fromPathData` and tests) |
| `String.fromCodePoint` | GS, GH, RN | surrogate arithmetic by hand, then `fromUtf16Codes` | a few lines; CPU |
| `charCodeAt`/`B64[i]` | YS, YH | `utf16Codes()` of a constant | `base64` CPU |
| Template literals, `join` | RN, YH | `+` | none to speak of |

### Number formatting and parsing

| Wanted | Who | Workaround | Cost |
|---|---|---|---|
| Number to text | YH, GH | **exists** (`"" + x`); those two wrote digit loops | YH `intText` 14 lines and CPU for `noteName`; GH `intStr`, `digitStr`, `fmt1` 24 lines, `pathData` about 5x |
| `toFixed(n)` | RN | signatures bent to return records instead of English | two entries' shapes changed in the harness |
| `toString(16)`, `padStart` | CS, CH | 16-entry table or code arithmetic | 3 to 8 lines |
| `parseInt(s, 16)`, `Number(s)`, `parseFloat` | CS, CH, GH, GS, SA | digit loops by hand | CS 10 lines (`hexDigit`, `channel`, `linear`), grotesk 22 to 44 lines; both may differ from `Number` in the last bit or on odd input |
| `String(x)` | RN | `"" + x` | L001 with a false fix (D4) |

### Math and numbers

| Wanted | Who | Today |
|---|---|---|
| `Math` as ECMAScript's | all | the harness declares all but `random`; **a real Dialect declares each member itself**, so no leg met that wall |
| Math on a GPU target | RN | only a Dialect's bare intrinsics have a spelling (R002) |
| Integer and byte ops | YS, YH | bit operators work and match; `%` byte splitting is the slow way (section d) |
| `clamp`, `lerp`, vectors | none asked | not recorded either way |
| Exact math across engines | FS | only what is written in the subset |

### Other

| Wanted | Who | Workaround | Cost |
|---|---|---|---|
| Byte buffers, little-endian writes | YS, YH, RN | growable `f64` list, one item a byte | `encodeWav` at its longest uses 5,760,060 of 10,000,000 list items |
| A shared home for helpers | FS, [backlog](backlog.md) | copy per package | nothing to measure yet |
| Random numbers, dates | none | a Dialect handle; never ambient | |

## d. Speed

Loads on this machine were 19 to 42 throughout. **The checker's own medians (7 samples) are not stable under that**: the same reference entry read `encodeWav` 6.7x in the README's table and 1.64x today, `renderPatch` 1.6x and 0.90x, with the middle half of samples spread by 378% to 1,244%.

| Entry | README table | `check.js` today | Isolated, emitted | Isolated, other sides |
|---|---|---|---|---|
| `encodeWav`, reference | 6.7x | 1.64x | 4.8 to 5.1x | rewrite as plain JS 4.6 to 4.7x; counters stubbed 4.4x |
| `encodeWav`, YS / YH leg | | 2.24x / 7.20x | 1.6x / 5.1x | stubbed 1.7x / 4.3x |
| `shape`, reference | 4.4x | 7.87x | 2.0 to 2.3x | plain 1.2x; stubbed 1.3x; only `$enter` stubbed 1.5x |
| `shape`, YS / YH leg | | 5.20x / 2.91x | 3.1x / 1.7x | stubbed 1.5x / 1.3x |
| `poly`, reference | 2.0 to 3.9x (with `ring`, `band`, `path`) | 2.45x | 1.6 to 1.7x | plain 0.96x; stubbed 1.0x; `$enter` alone 1.35x |
| `pathData`, reference | 1.5x | 1.42x | 1.26x | plain 1.04x; stubbed 1.12x |
| `pathData`, GH leg | | | 5.1 to 6.3x | stubbed about the same |
| `renderPatch`, YS / YH leg | | 1.94x / 5.15x | | |
| `photograph`, scene reference | 1.35x | 1.40x | | interpreter 10.9 s a frame |

Commands: `check.js`: `node scripts/bench-port/check.js <task> <folder> <entry>…`. Isolated: `CLOCK=wall P speed <synth|grotesk> <entry> 21`, with `DIR=scripts/bench-port/legs/<leg>` for a leg and `STUB=enter` for one counter; the ratio is of the minima.

### Causes

| Ratio | Established | Evidence | Guess or open |
|---|---|---|---|
| `encodeWav` about 5x | The rewrite's generic byte writer, `((x % 256) + 256) % 256` in a loop, not the kit | `P wav`: against `Uint8Array` + `DataView`, two bit-op pushes onto a growable array 1.4x, a bit-op loop 1.5 to 1.6x, the `%` loop 5.0 to 6.0x, the `%` loop into a typed array 4.2 to 4.7x. YS used bit ops and pushes: 1.6x | Whether authors chose `%` because no doc shows byte writing |
| `shape` about 2x | CPU-tier counters are most of it; of them the per-call `$enter` (depth, step, `try/finally`) is largest | stubbed 1.3x against 2.2x; `$enter` alone 1.5x; `$step` alone 2.2x; cells alone 2.0x | The rest (1.2 to 1.3x) is a new record per step instead of mutation: the plain-JS rewrite shows it. The stub keeps the `try/finally` |
| `poly` about 1.6x | Counters, all of it | plain 0.96x, stubbed 1.0x | At 60 to 110 ns a call the loop is part of both sides |
| `pathData` | The kit costs 1.2 to 1.3x with `"" + x`; GH's 5x is its own digit loop (16 passes with `10 ** p`) | `P speed` on the reference and the leg | |
| `renderPatch` YH over YS | YH makes about six times the list items before trapping (1,154,024 against 198,205) | `check.js synth <leg> renderPatch` | that allocation is the speed difference; not profiled |
| `check.js` figures above the isolated ones | spread of hundreds of percent under load | its own spread column | that running interpreter and differential in the same process also disturbs the JIT; not tested |

### Budgets

| Figure | Value | Command |
|---|---|---|
| Pad preset phrase (331,191 samples) | reference traps; README: 70.5 steps a sample, first 3.2 s fit | `check.js synth scripts/bench-port/fixtures/synth-ref renderPatch` |
| YS leg, same | traps with 198,205 list items made (about 50 steps a sample); original 99.7 ms today | `check.js synth scripts/bench-port/legs/synth-sonnet renderPatch` |
| `encodeWav`, 20 s, 96 kHz, 24 bits | fits: reference and YH 9,600,060 steps, YS 1,920,060 (no write loop); 5,760,060 list items | `check.js synth <folder> encodeWav` |
| scene `photograph`, 64 by 48 | fits: 2,193,640 steps, 46,319 list items | `check.js scene scripts/bench-port/fixtures/scene-ref photograph` |

**How a program is written changes whether it fits**: a helper call costs a step, so a write loop in a helper cost five times the steps of inline pushes.

## e. Ways to enable each behavior

No ranking. "New" marks an option no source named.

### E1. Hand back lists built at run time (L1, L2, L3)

1. Docs only: say which positions the cap crosses (result, record field), and show the flat-nodes-plus-ends encoding and GS's copy-the-input trick (or declare it unintended and close it).
2. Let the cap cross list items, `opt` and unions, trapping `capacity` there too (LS, GH).
3. A checked conversion the author writes, `bounded(<xs>, <max>)` (LS).
4. New: check each `return` and each `push` against the declared type from the outside in (contextual typing), so a list is born with its maximum and never needs a cap.
5. New: a declared signature may say "growable" at a boundary, bounded only by the cell budget, for CPU-tier entries; GPU and hashing places keep maxima.
6. A way to name an empty list's type (`list(<type>, <max>)` as a value), which also serves L9 (GH).
7. New: named types in a library file (one `signatures.js`-like declaration the code refers to), used by 4 and 6.

### E2. Build a list without the CPU tier (L4, L6)

1. Docs only: show `[...a, x]`, the `queries` list and the CPU tier switch; say plainly Bench cannot `map`.
2. A bounded `map` keeping the source's maximum (YS, GS, CS).
3. `push` allowed in a counted Bench loop under a declared maximum (LH, LS).
4. Make every query (and `map`) part of every Dialect, retiring the `queries` option (smaller surface).
5. New: a fixed-count constructor, `listOf(<n>, (i) => <v>)`, which also builds constant tables (X7) and covers `Array.from`.
6. New: infer the maximum of a pushed list from its loop bounds, keeping the code as written.
7. New: let the CPU tier be the library default and Bench the thing a slot asks for, so "drops to CPU" stops mattering outside GPU slots.

### E3. One function, several types (T1 to T5)

1. Docs only: state "one helper, one type, from its calls", and the traps: literal lengths, string order, `??`.
2. Specialize a helper once per distinct call type (FS, backlog "growing Bench").
3. Join list maxima to the larger (and a literal's length to unknown) instead of refusing; make the union of string literals order-free (T4 alone is a bug fix).
4. Optional declared parameter types on a library function, so the body is typed by the declaration, not the callers.
5. New: type the body so `??` on a never-empty value is a hint, not an error, in helpers (the dead default costs nothing at run time).
6. Diagnostics only: name the two call sites and the one difference in every L014 and L003, including list maxima and `len`.
7. New: have the checker lower the whole library at once from the first run, so "passes alone, fails together" cannot happen (T5).

### E4. Records of varying shape and state (R2 to R6, R8, R10)

1. Docs only: "make every return one shape; build enums through one ternary function; `s.t ?? d`".
2. Read a member present in every arm of a union (and as optional when present in some).
3. Join literals of one field into an enum, and objects into one record with optional keys, at return joins (extends `bdc19156`).
4. Check each return against the declared type (contextual typing), so `null`, omitted keys and literals fit (LH).
5. Widen a `let` of an enum to the declared enum, never to `str` (YH, GH; fixes R5 and R6).
6. Tagged unions with narrowing on a literal field.
7. Record spread in a literal (R8).
8. New: let a local's type be written once, as the zero value of a named type.

### E5. Change state in place (R7)

1. Docs only: "records are values: return the new one and store it back"; show it for a voice list.
2. Field stores on records the lambda made, in the CPU tier (YS).
3. Field stores on a `let` record, rebuilt as vector components already are (keeps values, adds syntax only).
4. Field stores on items of a growable list, `<xs>[<i>].<f> = v`, lowered to read, rebuild, store (YH; no new aliasing).
5. New: record spread (E4.7) alone, which shortens the rebuild.
6. New: have emitted JavaScript reuse the record when the old one is dead (speed only, no surface).

### E6. Know a value is there (N1 to N5)

1. Docs only: put the rule (a `const`, `== null`) in `lambdas.md` and API.md ▸ the CPU tier; fix "write `??`".
2. Diagnostics only: L008 after a `===` or member check names the working spelling, with the rewrite.
3. Narrow parameters (they cannot be assigned, L013) and members of values that cannot change.
4. Make `=== null` narrow where the type's only empty value is null, and keep refusing it for index reads.
5. Treat `==`/`===` against null alike (normalize `undefined` to `null` in both backends).
6. Follow length aliases and member paths in the counted-loop rule (LH, GH).
7. A read that traps (`<xs>.at(<i>)` or an operator), the draft's open question 2; serves second-list reads.
8. New: iteration that hands the index and item together (`for (const [i, x] of …)`) or zipped lists, so fewer reads need proof.
9. New: narrow by which lists can alias, instead of by type, for N4.

### E7. Look up and dispatch by name (R9)

1. Docs only: the `if` chain over an enum, and parallel lists.
2. Constant object read by an enum key (`<table>[<k>]` where `<k>` is `enumOf` the keys).
3. A `switch` over strings or enums.
4. Function values for top-level helpers (`fnref`, drafted, unbuilt).
5. A bounded `Map` type with `get` (and a declared maximum).
6. New: a search query over records (`find` by key), which `queries` already gives; say so.
7. New: signatures that take keyed data as lists of named records, generated by the kit at the boundary, so adapters stop being hand-written.

### E8. Text in and out (strings, section c)

1. Docs only: say `"" + <number>` writes JavaScript's text; show hex by table and parsing by codes.
2. Declare `"" + <number>`, then `String(<x>)` with the same meaning, so both obvious spellings work.
3. Intrinsics for `toFixed`, radix text, `parseNumber` with ECMAScript's rules (GH, CH).
4. Read-only string methods in the CPU tier (`length`, `charCodeAt`, `slice`, `indexOf`, `includes`) instead of the code-list copy.
5. Bounded string reads in Bench, or a fixed-width `str` type (CH).
6. A kit library of parsers and formatters written in Bench or the CPU tier (backlog).
7. New: typed boundary values (a `color` or number type parsed by the host at the edge), so Programs never hand text to computation.
8. New: report an unknown `String`, `parseInt`, `toFixed` with the spelling that works.

### E9. Find out what exists (D1, D2, L5, X7)

1. Docs only: one author page for a library: file form, tiers, helper typing, narrowing, list and string surface, budgets.
2. Generate a "what a lambda has" sheet from the Dialect, as the package reference is generated.
3. L002 on a list names what the language has instead (the query needing a declaration, or the loop).
4. Make queries and pure constant calls defaults, retiring both options.
5. New: have the harness declare them, so the next legs test the kit and not the omission.
6. New: a `wb` command that lowers a bare library file, so an author can probe without a Dialect.

### E10. Reusable algorithms: sort, search, parse (L7, L8, section c)

1. Docs only: recipes (insertion sort, head index, hex digit). Recipes get copied, with their costs.
2. Built-in methods with stated semantics (stable `sorted(<list>, <key>)`).
3. A standard library written in Bench, shipped with the kit and lowered into the Program like a Dialect's `library`.
4. Library entries as real `lib/*.js` files a package imports (stage 4).
5. Intrinsics with a JavaScript `ref`, per Dialect (cheap, but each one is unlowered code unless it also has a Bench body; see the no-escape-hatch ruling).
6. New: generate each method from one Bench source per element type (needs E3.2).

### E11. Compute constants (X7)

1. Docs only: point at `constants: { calls: "pure" }` from API.md and the L004.
2. Make `"pure"` the default.
3. Let a constant call a CPU-tier function, run once at build under budgets.
4. A fixed-count constructor in Bench (E2.5).
5. New: take tables as data files.

### E12. Run at real size (B1, B2)

1. Docs only: print the budgets and what costs a step and a cell; show block rendering.
2. Budgets a slot or library function declares, part of the content key (the draft's own plan).
3. Budgets that scale with a declared output maximum (YS, YH).
4. Do not charge a step for a call to a function that cannot recurse; charge loops only.
5. Long jobs sliced through state, a block of samples per step (the draft's answer; needs a runtime that can).
6. New: prove a loop's bound where possible and charge its count once on entry.

### E13. Speed (section d)

1. Docs only: show bit operations for bytes and `"" + x` for numbers.
2. Cheaper `$enter`: no `try/finally`, counters in locals, non-recursive calls uncounted (E12.4).
3. Inline small helpers in emitted JavaScript.
4. Skip counters in functions a static bound covers (Bench called from CPU).
5. A byte list type that emits as a typed array.
6. New: emit field stores over a dead record (E5.6).
7. A wasm backend (FS), which changes all the ratios and needs its own measurement.
8. Measurement first: have `check.js` time in a fresh process with more samples and CPU time, so figures can be compared.

### E14. Diagnostics that lead somewhere (D3 to D8, N6)

1. Docs only: a page of "when you see L0xx on this, write that".
2. Fix the individual messages (a table above is the list).
3. A test that applies every fix line and checks it lowers (`bdc19156` did this for some optional tips).
4. Report only the first cause: suppress follow-ons from a value already refused.
5. New: carry both places in a cross-function error (caller and read).

### E15. The GPU and packages (B4, B5)

1. Docs only: say strict Bench is not GPU-ready, and what a pixel slot can use.
2. f32 library signatures plus structs and small lists in GLSL.
3. Bare spellings for the standard `Math` members in every Dialect.
4. A WGSL target with structs and arrays (FS).
5. Treat GPU as a separate Dialect-level subset with its own checker run while authoring (the findings' advice).
6. Package functions (stage 4) before any of these, so there is something to call.

## Not covered

- The GLSL refusals were not rerun entry by entry; they are as `check.js` prints them.
- Lens and scene legs were not timed.
- Items marked "not rerun" are quoted from their source.
