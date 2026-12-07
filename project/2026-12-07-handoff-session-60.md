# Handoff: session 60 (2026-12-06 to 07)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus fixed the live page's memory (`mem60`), planned the page core (`plan60a`) and bench-gpu (`plan60b`), drafted the GPU spec (`gspec61`) and ran the page core design pass (`design61`).

**The live page is done but for screenshots, and the next two big trees are planned, designed and started.** The drag's memory is bounded (a 300-frame drag grew ~1 GB, now ~8 MB, with no `unsafe`); the live page gained the generated controls view, bind slider ranges, release-outside cancel and the device double-log fix; the spot diagram draws per field in micrometers. ZmcE7w (the page in Rust) and 4Czla0 (bench-gpu) each have a plan with leaves imported, Ben's forks are ruled, the page core design is settled, and the first leaves of each landed: the composed run's rebuilds and timeline, the `gpu` word and slot check, and the bench-gpu crate. Every commit of the session was reviewed.

## Next

1. **p8UBsO's screenshots** (6Jk, b8h, pLS): no agent here has a browser (the Chrome extension is not connected). Ben, or a session with a browser, screenshots https://claude.ai/artifact/W8Du6bgREgsBTf7DuTQ3jJ (republished this session) and the downloaded file from file://. Closing p8UBsO closes Apu7z9 (its other criteria are marked), which unblocks ZmcE7w's and 4Czla0's blocked leaves and 4jWnye. The leaves already under them can be claimed now (`blockedBy` does not lock).
2. **ZmcE7w's first slice** (project/2026-12-07-page-core-plan.md, design in project/2026-12-07-page-core-design.md): `abi` (mPo7Dv, wire format: review before `dock`) and `texts` run together, then `dock`, `panes`, `slice`. `audio-spike` (pgegYG) needs a browser. `session` waits on `slice`; it must handle `xmwtPq` (replay checks inputs against the first build), since recovery replays the log.
3. **4Czla0's next leaves** (project/2026-12-07-bench-gpu-plan.md): `abi` (JGHsX5: shares the VERSION bump order with mPo7Dv, numbers fixed in the design doc; the vocabulary test bans `shader`, which `gl.createShader` trips: see its note), the `surface` leaf (links bench-gpu into wb-wasm, measures SIZE, builds the spec's option c pixel input, relaxes A032 for the surface case), the `shading` package, then the dogfood. `f32 in` ranges are ruled (below); build them in the word or aggregates leaf.
4. **Issues filed this session:** `PycsBG` (target_bounds ignores an int's width; W009 docs disagree), `JT8iIh` (control_input rounds any number into an int), `luqod8` (a Control cannot declare `to:`: device gestures never open), a bind slider on an unbounded int, `JhY210` (a compiled step's fixed cost and hash are slower than the tree walker's), `xmwtPq` (replay judges inputs against the first build), `1fldqC` (`+|` passes the slot check but not lowering), `lQ6CPi` (uniform limit off by one), `a9CW1W` (the GLSL guard prelude pinned only by goldens).

## Ben's rulings this session

- **Page forks** (delivery decisions, 2026-12-06): the chrome is Rust building wb-ui node trees (A1; the Bench-panel hybrid A3 parked in backlog.md); typed text is live everywhere (B1).
- **Core size:** one module; 2.2 MB gzipped is a point to report to Ben, not a hard line (2026-12-07). Now 2,010,883 bytes (`crates/wb-wasm/SIZE`, raised this session from a stale 1,930,213); the design projects 2.16 to 2.34 MB for the page work and 2.22 to 2.54 MB with the GPU tree.
- **GPU float to int:** `f32 in <lo>...<hi>` ranges, so `int(floor(x).clamped())` is the route (2026-12-07).

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| A HeldProgram owns its Checked by `CheckedRef` (borrow or Rc) and detaches the machine between calls; wb-run's Store retired | Rc inside the interpreter's machine; a freeing Store or self-referential run (unsafe) | if `with`'s two field moves per call ever show in a profile |
| The spot diagram's frame is micrometers around each field's centroid, panels side by side | one shared mm frame (the bug) | — |
| An int param takes int constant bounds only with a `Param<int>` place | constants typing the unannotated `let` | if `[settle.inference-basic]` ever lets a use settle a type |
| Seen travels beside the Event through `live_event_seen` (ABI stays 8) | new fields in Event | if more rich-event data appears |
| bench-gpu's small ints are R002; R009 is the slot check's "cannot follow" | each crate its own R009 | — |
| The controls form drops `touch-action: none`; only held buttons keep it | the whole form | — |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `50bef239` | Spot diagram per field, in micrometers (Ben's report) |
| `6363fa49` | rev60a: broken preview now W001, negated constant bounds, stepped-range W009 noise |
| `d0d2892c` | rev60b: unique-loops guards held by tests that fail on removal |
| `295f32bc` | misc60: session module eviction by use (1xSV57); int constant bounds with a `Param<int>` place (6XtG2t) |
| `ace7bb6a` | mem60: bounded drag memory (AwBTjS) |
| `f55c9d1b` | page61: controls view, bind slider range, release-outside (Seen), view-change drops previews (9JSkO1), device double log (tAlsUn) |
| `fdc41b37`, `bb36f510` | rev60d, rev60c: probes for f55c9d1b and ace7bb6a (nothing serious) |
| `20621a46`, `9ac1359d` | the page core plan (19 leaves) and the bench-gpu plan (14 leaves), imported |
| `a174f385` | meas60: slice 2 measured (hmeV71): compiled PEG 0.95x JS; FM synth needs 64+ samples a step |
| `6e7901b3` | gspec61: GPU spec drafts (MODULES.md, VIEWS.md); Ben's page rulings |
| `9ee6c4de` | comp61: composed run rebuilds, timeline, display frames (3lr1aW) |
| `3eafd0fb` | gword61: the gpu word and slot check (308PJE); Ben's f32 ruling |
| `33e72133` | glir61: crates/bench-gpu (MjhqTo) |
| `26ad746f` | design61: the page core design (pM6so3); SIZE raised |
| `f49dbcb8` | rev60e: composed run probes (nothing serious; xmwtPq filed) |
| (this commit) | rev60f: the slot check's int `abs` and float `%` misses, f32 of an f64 constant; red probes renamed; this handoff |

## Reviews and tests

- **Reviewed:** every commit above: rev60a (4a08c925, a8980a42, cc3a2984, 1b31c44f from session 59), rev60b (5ee8dfcc), rev60c (ace7bb6a), rev60d (f55c9d1b), rev60e (9ee6c4de), rev60f (3eafd0fb, 33e72133). Docs-only plan and design commits had the integrator's read.
- **Prerelease at wrap-up** (`npm run test:prerelease` on `f49dbcb8`, load 7.5): JS passed; every Rust binary passed but two, which failed only on four red probes of this session named without the `red_probe_` prefix (project/README.md's trap, date updated). They are renamed, and `cargo test -p wb-run -p wb-ui --test it -- --ignored --skip red_probe_` then passed. rev60f's commit (after it) ran the fast hook only; its ignored probe is named `red_probe_` too.
- **Suite times:** the hook ran Rust 30 to 50 s and JS over budget while agents built; not measured quiet.

## In flight

Nothing. No worktree is left.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`, `Tzsnle`, `HNw3H8`, `58T7Gs`, `Fnnkuq`, `sOLdwY`, `fVLRCw`, `tgRyi4`, `tGdPim`, `9paduC`, `Ee8oso`, `Tk9EGB`.
