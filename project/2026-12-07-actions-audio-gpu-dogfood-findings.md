# Actions, audio out and GPU functions: the dogfood findings

*2026-12-07, reader `dogread63`, leaves `vPgkcr` (actions and audio out) and `R8nM9C` (GPU functions). Method: [dogfooding.md](dogfooding.md). The drafts: [VIEWS.md](../kit/bench/VIEWS.md) "Actions (draft)" and "A GPU surface (draft)", [MODULES.md](../kit/bench/MODULES.md) "Audio out (draft)" and "GPU functions (draft)", [WORKBENCH.md](../kit/bench/WORKBENCH.md) `[wb.audio]`. Kits: [bench-page-dogfood](../scripts/bench-page-dogfood/README.md), [gpu-dogfood](../scripts/gpu-dogfood/README.md).*

## The batch

Eight legs, one reader. Every leg passed `check.sh` (the main thread reran it). Counts are `grep -c` of `GUESS:` and `STRAIN:` (and `GAP:`) in the leg's `.bench`; difficulty is the leg's own 1 to 5.

| Leg | Runs | GUESS | STRAIN | GAP | Difficulty | Notes |
|---|---|---|---|---|---|---|
| page lens-sonnet (CSV, tidy-up edit) | 1 | 2 | 1 | | 2 | the checker never looked inside either action |
| page peg-sonnet (tree file, slices) | 4 | 3 | 2 | | 2 | the one real error (`=> return`) was found only in a scratch copy |
| page fm-sonnet (FM bank) | 4 | 1 | 0 | | 2 | A009 on MIDI channel 0 cost a run |
| page fm-haiku (FM bank, `Stereo`) | 1 | 2 | 1 | | 2 | **not blind**: it says it had the parent session's context in view; the report was written by the main thread |
| gpu texture-sonnet | 4 | 0 | 1 | 2 | 2 | wrote the page's float-to-int route to the letter; `wb gpu` never ran on the real file |
| gpu texture-haiku | 2 | 5 | 1 | 3 | 3 | its own offset-and-`u32` cell index; no picture |
| gpu plot-sonnet | 2 | 0 | 0 | 0 | 2 | the only leg whose picture drew; no integers at all |
| gpu lens-sonnet | 4 | 3 | 2 | 1 | 3 | 21 R002 on a captured `[Optic max 16]` (the known gap) |

Every leg called its task a 2 or a 3. The drafts' own snippets carried the six action legs and the audio legs; what cost time was small missing facts and two messages that named the wrong cause. **The size of the massage was zero for the action and audio files** (nothing was rewritten to comply; the legs' own files are kept). **For the GPU float-to-int route it was the whole file**: texture-sonnet had to make a scratch copy with the route taken out (`clamp` for `.clamped()`) to get any picture, and that copy still met 8 R007.

**Section 14's predictions cannot be compared yet**: nothing in the drafts is built, so no built checker has spoken. Three predictions are worth holding for the leaves that build them: lens-sonnet expects `edit(p.surface[c.0].radius, c.1)` inside a `map` lambda to be legal (a Path built in a lambda, from a tuple field); texture-sonnet expects R007 to survive inside `vnoise` because `shade` clamps with `clamp`, which `[gpu.whole]` says is no proof (it is right: the note from `shade62` says the same); fm-haiku expects the handle `<part>.out.sound` to be refused unless `[wb.handles]` names it (the drafts now do).

## What this batch cannot tell us

- **An action's body is never checked** (A084 drops the `action` entry whole, and prints only the first). All three action legs kept their logic in plain `fn`s, as told, so those were checked; but peg-sonnet's one real error, `=> return <v>` in a match arm (E001), sat inside an action and passed `check.sh` silently, found only in a scratch copy. So a green run on an action file says almost nothing, as the kit README warned. See "Checker messages", item 1.
- **Nothing ran.** No action ran, no voice played, and `wb gpu` drew a picture for one leg only (plot). The audio and the action findings are about reading the drafts, not behavior.
- **fm-haiku was not blind**, so its guesses count less (it had nothing to guess from but the drafts and still found the best doc gaps, which is a point for the drafts' coverage and against the leg's independence).
- **The gpu check script's shape rule is looser than its message.** `gpu-check.mjs` line 131 counts the text `Param<`, so haiku's `let cellSize: Param<f64> = …` at top level passed while sonnet's unannotated `let cellSize = param(…)` failed with "`Param<…>` fields of the builder". That message sent sonnet to declare every slider twice (a top-level `let` the lambda captures and a builder field), which it then reported as a STRAIN. **The strain is partly the script's.** `[gpu.uniforms]` already says a Program's lambda may capture a top-level `let` or param (`[time.capture]`), so the second declaration is not needed. Fix the script: count `param(` calls, and say "params" not "fields". (Not done here: outside this brief's scope; listed for the kit's owner.)

## Findings by component

Each lists the behavior the legs wanted in plain words, the options, and a recommendation. "Fixed" means the drafts were edited in this change for a fact every reading agrees on; "Recommended" is not in the drafts.

### 1. Actions (VIEWS.md)

**1.1 What an action's file or edit needs named, and cannot name.** Legs: lens-sonnet (5 of its 12), peg-sonnet (1, 4).
- `Edit` was not importable by name (the snippet imported `edit` only). lens-sonnet used `plan.map((c) => edit(…))` only to avoid naming `[Edit]`. *Fixed:* the snippet imports `Edit, edit`; `changes:` is any `[Edit]` expression (a literal, a pushed `var`, a `map`), and a path's index is any computed `int` (`[path.each]` already said so; now said at the action).
- `type:` (media type) with a charset: *Fixed:* `type` is saved as given; text is UTF-8; `"text/csv"` needs no `;charset=`.
- `Gives` and `Step` as ordinary unions a plain `fn` can return: peg-sonnet invented a `Slice` union with a case no one-call action can reach, because it could not tell it may return `Step` from a helper and keep the match in checked code. Options: (a) say `Gives` and `Step` are plain unions of `view`, usable in any `fn`, so a helper returns `Step` and an action is a one-line wrapper; (b) a `Slice` helper type in the kit; (c) allow `action` bodies to be checked, so no helper is needed. **Recommended: (a) now** (it follows from "the view package's union"; the action leaf should test that a helper may build `.more(progress:)`), (c) with Checker messages item 1.

**1.2 A note beside a button before it is pressed** (peg-sonnet STRAIN; lens-sonnet asked where the second doc line shows). The behavior: "the source is empty" visible while the button is idle, or the button disabled. Today `.nothing(why:)` shows only after a press. Options: (a) leave it, since a press then explains (cheapest, and the task's wording may be ours more than a person's need); (b) the doc comment's note line is the idle note (static text only); (c) a hook, `ready(st, p) -> String?`, beside the action, whose answer disables the button and shows the words; (d) `.nothing` is also computed when the state changes and shown while idle (needs a run of the action per state: against `[action.receives]`'s "taken when pressed"); (e) a `disabled:` clause taking a pure function of `st, p`. **Recommended: (a) now, (b) as the answer to "where does the note show"** (say it: the note shows beside the button, as a title); (c) or (e) waits for a second package asking. Question 2 below.

**1.3 One call over a big input** (peg-sonnet). A one-call action walks a whole subtree under the hook budget, and a large tree traps `steps` (H013), with no way to ask for more. Options: say so in `[action.slices]` (any action whose work grows with its input should slice); let an action declare a larger budget; run a one-call action as a single slice with the page's Cancel. **Recommended: say so** (done in the drafts as a clause of `[action.slices]` below), nothing built.

**1.4 All edits or none, and one non-literal radius blocks the rest** (lens-sonnet STRAIN, unmarked). H011 refuses the whole edit when any target's argument is not a literal; a person gets no partial tidy-up. Options: keep all-or-none and report which edit was refused and why (a line per refusal beside the button); land the literal ones and report the rest; an `edit` that returns an `Edit?` the action may drop. **Recommended: keep all-or-none** (one undo step is the point) **and list the refused edits in the line**, a leaf for the actions builder.

**1.5 What the page said and the legs found clear.** `[action.decl]`, `[action.receives]`, `[action.cannot-read]` (`st.chosen`, `st.selected` were enough), `[action.gives]`, `[action.failures]`, `[action.slices]` (a work record with defaults; Cancel needing no code) read as clear to all three. peg-sonnet asked for the slice size: the hook budget's number; `[decide.budgets]` has it, and the action page could cite it. Not done.

### 2. Audio out (MODULES.md, WORKBENCH.md, VIEWS.md controls)

**2.1 Missing facts (all fixed in the drafts).** Both audio legs, sharing four of five gaps.
- The MIDI channel is 1 to 16 (fm-sonnet: cost one run, A009). `.triggers` `index` is `first` plus the trigger's place, and with MIDI the note's number (fm-sonnet GUESS, fm-haiku's key). Both from kit/page's `devices.js` and `keys.js`, which the Rust page must keep. Now in `[control.devices]`.
- A `Mono` write (`<port>.samples[<i>] = <s>`): the snippet showed only `Stereo`. Now in `[audio.output]`, with `f32(<x>)` for the sample, the loop bound, and a `Stereo`'s two lists.
- Whether the port's name is free (fm-sonnet "does the page say any name is allowed"): it is the parameter's name, as any port's (`[settle.port-names]`).
- The handle for the audio output: `<part>.out.<port>`, which `[wb.audio]` already wrote but `[wb.handles]`' table did not list (fm-haiku). Row now includes it.
- Whether a leg declares `Stereo`: it does not (fm-haiku used it bare, as the page meant, and got A002 because nothing builds it). Now in `[mod.kit-names]` as a draft addition.
- Whether `step` reads `block` from `p` or from the port's length (fm-haiku): equal by `[audio.block]`; the loop bound `<port>.samples.count` is now shown.

**2.2 Things the legs wanted that are not in the draft.** fm-sonnet, fm-haiku.
- *The samples made so far, a note's age in samples.* Options: (a) derive it: `t.now` is `block` times the step index over `rate`, so the sample count is a product the package can keep in its state (a `+|` counter), which is the cheapest and costs the kit nothing; (b) add `t.samples` or a `Time` field for an audio clock; (c) a kit helper. **Recommended: (a), and say it in `[audio.time]`** (not done: it states a design choice about `Time`, and the doc fix is one sentence the audio leaf can add).
- *A keys-down list.* Options: the package keeps a record per key, as both legs did (fm-sonnet's `Voice` list, fm-haiku's `[Voice max VOICES]`); a Control kind that reports the held set; a `.buttons` Control (already exists, one `bool` per button). **Recommended: nothing**; both legs did it in 15 lines and it is the package's.
- *Per-sample param values for smooth knobs.* Both legs smoothed once per block (a one-pole filter). Options: package smoothing (what they did); the kit hands a param's start and end value per block. **Recommended: nothing**; revisit when a leg hears zipper noise, which only a run shows.
- *A helper "finite and held to a range".* Both legs wrote `clampTo` (fm-sonnet) and `safe` (fm-haiku) by hand. That is `.clamped()`'s job (`[settle.clamped]`, `nan` gives the low bound), so the leg never found it: the draft's examples do not use it on an `f64`. Options: show `.clamped()` in `[audio.output]`'s clip sentence; a `limit` function in the kit. **Recommended: show `.clamped()`** in the audio draft when `f64 in …` range typing is documented there; a docs fix, left for the audio leaf (the form depends on how a sample is typed).
- *`Param` fields cannot be left unset* (fm-sonnet's 3 of 12). Four knobs are four required chain steps. The rule is `[builder.param]`; the why (a Program must say its starting value) is `[builder.once]`. No change; maybe one clause of reason.

**2.3 Unmarked facts that lined up with the design.** Both legs chose a block of 256 and four voices of 0.25 level, wrote a final clamp, kept a meter as a state `out` field (`[audio.views]`), and read a latency of about 175 ms from the ring. The ring's 170 ms default was the thing a leg would have chosen differently: neither leg could play, so no evidence either way.

### 3. GPU functions and the surface (MODULES.md, VIEWS.md)

**3.1 Float to int by floor, clamp, convert** (the leaf's open question; the plan's question 3 if "not natural").
- texture-sonnet wrote exactly the page's route and says: *No, not as a task-writer: three ideas for one* (the floor, a range type on a throwaway local, the conversion), then a mask to reach `u32`. The route reads fine once learned. texture-haiku said it reads as natural and wrote the same three steps (plus its own offset). The two legs that did not need it (plot, lens) found a float-only way (`floor` stays a float; `fract` of a ratio) and never met it.
- Both legs that wrote it needed a cell index for a hash, with a negative coordinate possible; the page showed the route but not that case, and the legs made two different choices (a mask, an offset of 32768). *Fixed:* a worked example in `[gpu.whole]` of float, clamp, int, mask to `u32`, in placeholders. A mask and an offset are not equal (the mask wraps, the offset shifts); the draft now shows the mask, because `[gpu.proven]` already lists it, and says what it costs.
- Options for the behavior "a cell index for a hash from a float": (a) the route as drafted, with the worked example (cheap, done); (b) `shade` gives `cell(<x>, <size>) -> u32` or an `ihash` over floats or ints, so no author writes the route (both legs asked for it: texture-sonnet 14.3, texture-haiku 14.2 on `bits`); (c) `floor(<x>).clamped()` straight to `u32` as one expression (`u32(floor(<x>).clamped())`, the range inferred from the target's type: one idea, not three); (d) a `cellOf` core function that is total and returns `int`; (e) accept `int(<x>)` in a `gpu` function and define it as total (saturating, `nan` is 0) on the GPU only, which breaks "the same results on the CPU" (`[gpu.flow]`); (f) leave it, as the leaf asks. **Recommended: (a) now, (b) in `shade`** (a package function is the cheapest place to hide it and keeps the language small), **and (c) as a design question for Ben** (Question 1): it removes the `let` with a range, which both legs called the odd part, at the price of the checker inferring a range from a conversion's target.

**3.2 The params' double declaration** (texture-sonnet STRAIN). See "What this batch cannot tell us": a script artifact. The real, smaller question: **a Program's `gpu` lambda cannot name its own builder's `Param` fields** (it has no `p`). Options: (a) capture the top-level `let` (already allowed, `[time.capture]`; say so in the surface section's example); (b) let a builder-field lambda take the Program as a second parameter; (c) a lambda reads `self.<field>`. **Recommended: (a)**; ask only if a real package wants (b). The `wb gpu --set` refusal of a param passed to a field (H011 "Computed", "NoPlace") is a checker message item (below).

**3.3 The `gpu` word.** All four legs found "the place says where the function runs" natural for a builder field (texture ×2, plot's view-held lambda). lens-sonnet found a lambda bound to a `let` needs the full type (A034), and wanted the lambda in place in `surface(…)`, which the draft's snippet already shows: it wrote the `let` for its own reasons (to keep the body above the node) and then called that a strain. *Fixed:* the surface section now says a lambda is written in place, with the view's locals captured, and what a `let`-bound one needs.

**3.4 The surface node.** All four found the rectangle, `y` up and the frame's units clear (`[gpu.pixel]` was exact). Two legs were "unsure" about row 0 and the rectangle's anchor: the page says it, but at `[gpu.pixel]`, far from `x`, `y`; *fixed:* `[gpu.surface-attrs]` says `(x, y)` is the least corner. lens-sonnet's frame had to exceed the surface so a label could sit outside it (STRAIN): `[gpu.surface]` already says labels go outside the rectangle, so the frame must be larger; it is what the page says, not what a person wants. Options: leave; a surface with `inset:`; frames whose extent grows by their labels (the `.svg` lets text overflow). **Recommended: leave** until a picture shows it.

**3.5 Known gaps met as predicted.** `f32 in` E001, `.clamped()` A057, R007 on `int(<x>)` and `u32(<x>)` (and on `vnoise` and `fbm`), R002 on a `[T max n]` capture and on a `for` over it (lens-sonnet: 21 findings; it wrote the page's shape exactly and drew nothing). Nothing new.

**3.6 Params as uniforms.** Clear to all (`f32(<param>.value)`, the uniforms table). plot-sonnet reads its params from `p` in the view and captures four `f32` locals: a good shape and the one the page should show for a view-held lambda.

### 4. Checker messages and a gap between the draft and the checker

For the builders; each with the leg that hit it. None changed here.

> **Done later (session 63, leaves `xfT0WO`, `BGQGQ5`, `YLzvf4`, `sBK8Gw`, `J8Pi1W`, `hxvmP0`, `57SQWY`, `unGZxE`, `sCbCII`, `iseWp9`, `NOwgIX`, `cHqpqY`, `55op5E`, `qgk4Ty`):** the words and fix-its of items 1 to 12, 14 and 15 are changed, and 13 is decided the draft's way (the checker accepts a `Path<T>` parameter or local where a `Path<T>` goes). Codes are unchanged. Item 1's other half, parsing and checking an action's body, waits for the actions builder: the message now says the body was not checked. Item 5's NOTE line about the script's shadow copy is in `scripts/gpu-dogfood/`, not touched. Reproduce: `cargo test -p bench-check --test it checker_messages`, `cargo test -p bench-syntax --test it messages`.

1. **A084 and the `action` entry.** The body is dropped unseen (all three action legs), only the first A084 prints, and a green run says nothing about an action. Builder: parse and check an action's body even while the entry is unbuilt (a stand-in with `Gives` and `Step` as plain unions), or have the message say "the body of this action was not checked". Also: `A005` on `Gives`, `Step`, `edit` could say "drafted in VIEWS.md, not built" (lens-sonnet 3).
2. **A026 on a field of an unknown type** (fm-sonnet, fm-haiku, both). "A computed property cannot be assigned" on `audio.samples[i] = …` reads as a rule about lists. The cause is `Mono` or `Stereo` being unknown (A002 at the declaration). It should say "`audio` has an unknown type (line N), so `samples` cannot be checked", or be silent when the receiver's type is unknown.
3. **A084's tip** (fm-sonnet). The tip offers `use "view" { Node, View, el, text }` where a bare `use "view"` is what the file needs; and an edit that inserts the `use` line after the edition line would be the fix-it.
4. **A009 on a literal outside a range** (fm-sonnet). Clear, but offer the nearest in-range literal as the edit.
5. **E001 on `f32 in`** (texture-haiku): "Start the next statement on a new line" reads as a fault in the line. It should say the ranged `f32` type is drafted, `[range.type]`, and not built (and the NOTE line should say which findings come from the script's shadow copy: A057 only).
6. **E001 on builder fields with no commas** (texture-sonnet): "Unexpected `cell`; expected `}`" should say fields are separated by commas. *Doc fixed* in `[settle.parser-choices]`.
7. **E001 on `=> return <v>`** (peg-sonnet): should say an arm that returns needs a block, `=> { return <v> }`. *Doc fixed* in `[rec.match-ends-function]`.
8. **A002 "no type `Int`"** (peg-sonnet): offer `int` (did-you-mean is case-blind).
9. **R007 prints `i32(<x>)` for the source's `int(<x>)`** (texture-haiku, texture-sonnet reads the same). Print what the author wrote. The `wb bench check` tip for a conversion should name floor, clamp, convert and `[gpu.whole]`, as `wb gpu`'s "not built yet" line does (texture-sonnet 8, texture-haiku 3).
10. **A034 "the type of `pt` is unknown" for a lambda bound to a `let`** (lens-sonnet): the tip sends the author to `(pt: vec2f) -> vec4f =>`; when the `let` is for a surface, offer `gpu (vec2f) -> vec4f` as the type. The A007 "expected `vec2f`, found `f32`" after it (three times) looks like fallout and should not print after A034.
11. **R002 `wb gpu` prints byte ranges** (`4216..4718`) not line and column (lens-sonnet); name the capture.
12. **`wb gpu --set <name>=<v>` refusals** "H011 (Computed)", "H011 (NoPlace)" (texture-sonnet): say what each means and which spelling to write; a param passed through a builder field is H011 though the `let` is a literal.
13. **A082 on `bind(<target>)` with a `Path<f64>` parameter** (plot-sonnet). **The draft and the checker disagree**: `[path.each]` says a path may be "passed to a function typed `Path<f64>`", and `[path.value]` allows it; the checker refuses `bind(target)` where `target` is a parameter. Builder: decide which is right (the draft's reading serves a `slider(<label>, <target>)` helper, which plot-sonnet wanted and could not write). **Recommended: the checker accepts it**, since a `Path` is a value of one render.
14. **`wb bench check` reports only some trapping functions per run** (three of five in the kit's own probe; texture-sonnet saw `bench check` list one R007 where `wb gpu` listed eight): a leg needs more runs than the file has problems. Report all.
15. **A002 then A001 for a missing `Extent` import** (plot-sonnet): the first says only "no type `Extent`"; both should say `view` exports it. *Doc fixed* in `[ui.frame]`.

## Questions for Ben

Taste or philosophy; each has a recommendation and does not stop the leaves.

> **Main thread (session 63):** all four taken as recommended, so the builders (XbeuRt, hWZ0LG, the GPU proof leaf) proceed on them; Ben may overrule any.

1. **Float to integer in a `gpu` function: keep three steps, or one expression?** The route `let <c>: f32 in <lo>...<hi> = floor(<x>).clamped()`, then `int(<c>)` (the page) against `u32(floor(<x>).clamped())` where the target type implies the range (a conversion that takes a clamped float directly). The leaf's open question; the plan's question 3. Both legs that wrote it called the range-typed `let` the odd part; none called it unnatural once read. **Recommended: keep the three steps, add the worked example and the `shade` helper (done and listed), and do not add the one-expression form until the proof leaf has run on real code**; the second form puts a range inference inside a conversion, which is a new idea, and a helper in `shade` hides the first one for free. Pick the other way if "a float-to-int should be one thought" is a value of the language.
2. **Does an action have a state before it is pressed?** A note beside the button when there is nothing to do (peg's "empty source"), or a disabled button. It is a small UI decision with a long reach: a pure function of the state computed on every change makes an action a view's sibling, not a one-shot. **Recommended: no; the note line of the doc comment is static, and `.nothing(why:)` explains after a press** (finding 1.2).
3. **Should an edits action land the edits it can?** All-or-none is safe and gives one Undo; one non-literal radius blocks the rest. **Recommended: keep all-or-none and report each refusal** (1.4). It is a call about how much the Program's text is trusted to stay whole.
4. **Is a `Param` field with no default a good rule when a package has four knobs?** fm-sonnet's complaint. It keeps a Program's starting values in the Program (`[builder.once]`). **Recommended: keep**; revisit if an agent writes a package with ten.

## Changes made in this change

| File | Change |
|---|---|
| `kit/bench/VIEWS.md` | `[control.devices]`: a `.triggers` record's `index`, its velocity, the MIDI channel 1 to 16 and what no channel means; `[ui.frame]`: `Extent` is the `view` package's; `[gpu.surface]`: a lambda in place and a let-bound one's type; `[gpu.surface-attrs]`: `(x, y)` is the least corner; Actions: the snippet imports `Edit`; `[action.gives]`: `type` is saved as given; `[action.edits]`: `changes:` is any `[Edit]` expression; `[action.gives]` and `[action.slices]`: `Gives` and `Step` are ordinary unions a plain `fn` may return, and a one-call action over input of unbounded size should slice |
| `kit/bench/MODULES.md` | `[mod.kit-names]`: the draft `Mono` and `Stereo`; `[audio.output]`: a `Mono` write, the port name, the loop bound, `f32(<x>)`; the draft note: A026 is fallout of the unknown type; `[gpu.whole]`: the float to cell-index example |
| `kit/bench/WORKBENCH.md` | `[wb.handles]`: `<part>.out.<port>` names an audio output |
| `kit/bench/LANGUAGE.md` | `[settle.parser-choices]`: builder fields and commas; `[rec.match-ends-function]`: an arm that returns is a block |
| `scripts/bench-page-dogfood/kept/`, `scripts/gpu-dogfood/kept/` | the best leg of each task (a Sonnet leg each: lens, peg, fm; texture, lens, plot), with its `REPORT.md` |

Not kept: fm-haiku (not blind; its findings are above), texture-haiku (no picture, its findings above). The leg folders are untracked in the main checkout.

## Follow-ups for the leaves

- `XbeuRt` (actions): finding 1.1 (a helper may return `Step`; test it), Checker messages 1, 3 and 13, and 1.4's refusal list.
- `hWZ0LG` (audio): 2.2 (`t.now` and the sample count in `[audio.time]`; `.clamped()` in `[audio.output]`), Checker messages 2.
- The GPU leaves (`Afl3jB`, `MrCyKn`, the proof leaf): 3.1 and Question 1; `shade`'s `cell` helper; Checker messages 5, 9 to 12, 14.
- `scripts/gpu-dogfood/gpu-check.mjs` line 131: count `param(`, not `Param<`, and say "params".
