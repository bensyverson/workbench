# Handoff: views have the page, a view as a pure function, and the workbench-as-a-Dialect spike

*2026-11-29, end of session 13 (the main thread ran on Fable; agents were Fable and Sonnet, blind legs Sonnet and Haiku, no Opus at Ben's word). Picks up after [the view contract handoff](2026-11-29-handoff-view-contract-and-dogfood.md). This session's commits are `978ef6d..` HEAD (20). Ben was present all session.*

## Needs Ben's eyes

1. **`render` is taught first** for SVG and static-markup views, the custom element the escape hatch: he agreed pending the blind legs, and [the legs](2026-11-29-render-legs-findings.md) support it (both pages work by eye). Not said again by him after the legs; kit/API.md already teaches that order.
2. **`Ss0skm`: a render view's unescaped state text runs as script.** A workbench opened from a link can carry such text in its Program or a data file. The integrator leans to the shell refusing `<script>`, `on*` attributes and `javascript:` URLs; the other option is an escaping template in the kit (new API surface). Not decided.
3. **`0S6qIS`: what "a drag holds" compares.** Since `03c35f1` a Grip drag is dropped when the part's record changes by anything but that drag, so a part a param wire rebuilds every instant has Grips that never hold. The integrator leans to comparing the drag's site (address and range), not the record's identity. Not decided.
4. **`TWsc2F`, F1 and F4**: whether an override that replaces a whole lambda rescans the file's facts or the invariant states the limit; and that an Argument address names no part, so a glue applies it to every part with a call at it.
5. **[The spike's](2026-11-29-workbench-as-a-dialect-spike.md) five open questions** (one file per part or per workbench; part names as identifiers; nesting's customer; whether `compose()` retires outright). Question 3, the fork, waits for the dogfood by his ruling.
6. **Two gotchas were deleted** in the Traps migration as covered by harness.md (commands containing "git" refused; inline scripts with backticks refused). The first recurred this session. Say if either should come back as a Trap.

> **Ruled after this was written, the same day.** Ben on item 2: "We can refuse <script>"; on the rest: "I need to look at the spike questions next session, but I'm open to your recommendations on the rest." So: **item 2** is ruled (the shell refuses `<script>`, and by the integrator's reading `on*` attributes and `javascript:` URLs with it; no escaping template); **items 3 and 4** go the integrator's way (a drag holds while its site stands; a whole-lambda override's limit is stated, not rescanned; an override handed to a glue names its part); **item 1** stands (`render` first); **item 5** waits for him; **item 6** was not answered. Each is a note on its issue (`Ss0skm`, `0S6qIS`, `TWsc2F`). None is built.

## What happened

1. **Views have the page** (`829a3cf`, leaf `WWgEfw`). The layout takes the window under the header (1184 by 956 at 1600 by 1000; it had about 467 wide); every layout node fills a sized box, so a column split has a height; the host sizes a framed view's slot from its frame's extent. **The frame rule changed**: a frame fixes where a point lands and nothing else; text, strokes and handles are CSS pixels (the draft carries a dated correction). The "blank photograph" was the same column-split collapse, not a second bug. Screenshots are in `local/WWgEfw-shots` (not committed).
2. **A view as a pure function** (`8b3f695`, leaf `X7ckxu`). `render: "./<file>.js"` in a view's declaration; `kit/view` holds the shell element `<wb-view>`, an in-place patch with no keys (66 lines), a markup parser, the frame landing, the gesture attributes, and the render check (W001 to W009); `kit/page/host` holds a fuzzer generated from the declarations (in `npm test` and the prerelease suite) and the load-time check; the lens trial has a `render` mode. Measured in WebKit: a drag across 40 previews commits where the pointer ended, typing loses focus on 0 frames, a range input is overwritten on 0 frames.
3. **Two blind render legs** ([findings](2026-11-29-render-legs-findings.md), `a88f912`). Sonnet: 307 s, $1.51, clean, no massage. Haiku: 525 s, $0.80, three T118s that are one kit defect (`XOeVvW`). Both pages work by eye.
4. **Three reviews**, each with fixes integrated:
   - of the prototype (`86eb024`): six fixed, among them a NaN `time` that made every later input refused and a Grip lambda that threw every frame;
   - of the instant at 0 and the view-event checks (`dc7bb31`): the instant at 0 could be made late; fixed;
   - of the override fix: nothing serious, four low gaps filed (`TWsc2F`);
   - of the page and the render shell (`e7dd98a`): **the render check, the fuzzer and T117 all passed a view whose in-view inputs the host refuses on every event**; W009 now judges what the markup sends by the host's own functions. Both recorded legs were rechecked with the stricter checker and their verdicts stand.
5. **A run of demand parts steps once at T = 0** (`2249c4d`, `EVZck1`). The issue's first title was wrong (a wired value change already woke a demand part); the gap was no instant at 0. Ben asked the integrator to make the call.
6. **View events** (`03c35f1`): `wb-grip` takes `phase: "cancel"` and the host drops a held drag on a scrub, a seek, a new text or another edit's rebuild; a view reaches only its own part's Controls (N013); a Control's declared range and a text's length in code points are refused, never clamped, where every input is accepted (kit/run's `control-input.js`, N012).
7. **An argument override is applied at its call** (`0049776`, `BpoRVB`; Ben ruled the root fix on condition that a drag's preview stays cheap). It adds about 0.01 ms to a 0.3 to 3.4 ms rebuild (`node scripts/override-bench/bench.js --n 3000 --warm 800`).
8. **The workbench-as-a-Dialect spike** (`62620ca`, leaf `lE1NU0`), at Ben's question whether the Workbench API should be "just another DSL". Half right: the glue written as a Grammar builds the same composed record and plays in the unchanged host, but the Definition API cannot take another Dialect's Program or its ports as argument values, and none of the session's four boundary bugs would have been prevented. **Ruled** (the spike doc's Rulings): the host's contracts go into the composed record now; then a blind dogfood of the one-file form against today's glue; the API grows the two argument kinds only if that leg favors it.
9. **The shared rules were updated by Ben mid-session** (`3f962cf`), and the gotchas moved to Traps sections in folder READMEs (`37bc510`): the AGENTS.md head has a "What to read, when" table, the local reviewer ruling went (the shared review module carries it), and `project/README.md` holds the worktree and integration Traps.

## Decisions made by the integrator

Each with what was passed over, and when Ben would pick that instead.

- **The instant at 0** (`EVZck1`). Passed over: documenting a ticking workaround; stepping at 0 only parts with a wired value input. He would pick the first if a part's first step must mean a person acted.
- **`wb-grip` gains `cancel`** (`Afg8h5`). Passed over: a required `start` phase (a commit alone could no longer be a whole drag).
- **A view reaches only its own part's Controls** (`0LzVlH`). Passed over: shared Controls reachable from any view. He would pick that if a view is meant to be a general remote for the page.
- **A Control's range is refused, not clamped** (`lLKfZP`). Passed over: clamping. He would pick it if senders that overshoot by rounding matter more than a log that holds only what was sent; the device adapter was the one such sender and now clamps itself.
- **The frame rule, option (a)** (text in pixels). Ben: "I'll trust you and let's see how it goes." Passed over: everything scales and a view draws text outside the scaled box.
- **The patch has no keys.** Passed over: a keyed diff. A view whose list changes in its middle under a focused input is a custom element.
- **The camera trial's T208 test was rewritten** (it asserted the trap the instant at 0 removed), and a test pins that a demand camera is exposed.
- **The AGENTS.md head**: the Documentation list became the table the new rules name; the test-folder Trap was added to `project/README.md` as repo-wide.
- **The dogfood of the spike's Grammar gets a throwaway one-file form first**, so a loss cannot be the one-file-per-part workaround's. Ben: "Ok sounds reasonable."
- **Old logs**: a demand-only log, and a log holding an out-of-range Control record, recorded before today no longer replay (N005; N012 at `createRun`). No compatibility switch; the repo holds no such log.

## Review

- **Reviewed** (labeled): `WWgEfw`, `X7ckxu`, `EVZck1`, `Afg8h5`, `0LzVlH`, `lLKfZP`, `BpoRVB`, and the prototype commits `aa8a6e2` and `54223d8`.
- **Unreviewed:**
  - `e7dd98a`'s W009 widening in `kit/view/check.js` (about 90 lines, fail-closed): a reviewer's own fix, read by the integrator, with no fresh verifier. `review.md` asks for one.
  - `dc7bb31` (the late instant at 0) and `86eb024`'s six fixes: reviewers' fixes read by the integrator only. `86eb024`'s Grip fix is in `kit/page/grip-desk.js`, older code, and changes the canvas stage.
  - The spike's code (`scripts/workbench-dialect-spike`) is a record under a `spike` label, exempt until built on.
- **Never checked in a browser by anyone**: a drag with a real held pointer that moves (sleepy gives a click, not a held move), Escape and lost capture with a real pointer, a Grip in a mirrored layer, a scrolled `fit: "width"` view under a press (`2tLQkY`). A person should try these once on `examples/render`.

## Prerelease

`npm run test:prerelease` at `e7dd98a`: 21 tests, 21 pass, 41 s. The planted-fault counts were not re-read this session. The fast suite is 3,786 tests in about 22 s (the budget is 30 s; it grew by about 4 s this session, 2 s of it the lens trial's render tests).

## Open

- Under `uskwCu`: `y0oBwd` (the clock source and each view's reachable Controls in the composed record) and `wPQDbH` (the blind dogfood of the workbench Grammar). **The deletion plan** (Draw, layers, the canvas stage) is still not written; it was waiting on the page work, the render prototype and their review, which are done.
- Issues (14 open, `job ls --issues`). New this session: `XOeVvW`, `Ss0skm`, `2tLQkY`, `6xjOAn`, `t94JA6`, `0S6qIS`, `TWsc2F`, `aQrHpd`, `85Nckm`. From before: `6GxilM`, `9PZnsI`, `APhChl`, `WzYBi5`.
- `job orient` still points at `wCaxl0` (the CPU tier decision, on hold by Ben's ruling). The work is under `uskwCu` and the issues.
- Kept probes are under `local/` (gitignored): `CGrcbD-probes`, `3KZ2hZ-probes`, `LwZkrX-probes`, `EPJBZJ-probes`, and the shots in `WWgEfw-shots` and `X7ckxu-shots`. A fixer needs them copied into its worktree.
- The dev server on port 8765 was already running and was used for the legs' screenshots.

## Next

1. **Fix `XOeVvW`** (a part-local Control takes a record with an unknown field), with the fuzzer's case as the red test; then recheck the Haiku render record unchanged: it should be clean. It also reopens the ruled steer-to-params path Sonnet was pushed off.
2. **A fresh verifier on `e7dd98a`'s W009**, and Ben's call on `Ss0skm`.
3. **`y0oBwd`**, then **`wPQDbH`**.
4. **The fuzzer goes on past a failure and generates `wb-edit`** (`2tLQkY`), and the small view-event leftovers (`t94JA6`, `6xjOAn`).
5. **The deletion plan.**
