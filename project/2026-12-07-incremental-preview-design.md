# A preview re-runs what the value reaches (leaf 7ifUxY)

Session 66. A Lens Bench slider preview cost a whole-workbench rebuild. This note says where the time went, what changed, and why the 34 ms target is not met yet.

> **Correction (perf67, 2026-12-07, later):** the levers were measured and three of them pulled, and "no rebind can remove it" was wrong for the wasm. With the parts' hooks compiled, the lens solve costs about 2.7 ms in the wasm, not 45. And `focusPlane` cost about 25 ms there (the views run on the tree walker). Wasm-dev `liveevent` per Lens Bench preview (`node scripts/preview-cost/preview-cost.mjs`, pass 1, load about 2 to 5): before 100 to 107 ms (release `--wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm`: 100 to 106). (1) Parts' hooks compiled in the run worker (`SessionRun::with_compiler`, `LiveBench::open_on`): 70 to 81. (3) `focusReport` moved into `solve` (`Solved.focus`), so the Focus panel only reads it: 44 to 45. (4) One check shared by the parts of a rebuild (`SharedCheck`): 38 to 39. Then a memo, keyed by the text, of what a build key parses off package files (`wb-run/src/text_memo.rs`): 36 to 38. Also checked once per thread: the IR lowering's core bodies. The last two were not measured cleanly: the load went to 9 to 23 (other agents). **34 ms is not yet shown to be met.** A `node --cpu-prof` split at 38 ms (wasm-dev, per preview): the recompile of the design part 10.6 (IR lowering 2.3, cache key 2, LIR lowering 5.4). It misses the cache because the written literal changes the param's constant and every later span in the workbench file. Then the check 5.2, the scope and key parses 6.9 (now memoized), init 2.7, and the redraw 11 (draw 3.8, panel settle 2.7, show 2.6). Still open: the recompile (a cache key that does not cover a param's build-time value or entry spans: bench-wasm work), and lever (2), hidden tabs (about 4 ms: an ABI event from the editor core's dock through the page). Native is unchanged (68 to 74 ms): natively there is no compiler, and the focus now runs in `init`.

## Where the time goes

All native numbers are from `cargo test --release -p wb-core --test it a_slider_preview_costs -- --ignored --nocapture` (`crates/wb-core/tests/it/lens_preview_cost.rs`), at a load average of about 7 to 10. The split comes from temporary `Instant` timers around each stage (taken out again) and from `sample` on a symbolized build (`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_LTO=false`). The split below is for one `sensor` preview, before this change:

| Stage | ms | What it is |
|---|---|---|
| `compose_text`: check | 3.9 | parse and check the whole text |
| `compose_text`: `Program::build` | 0.2 | the constants |
| `compose_text`: `wb_workbench::compose` | 31 | almost all in `parts::read` → `extents_of`, which runs the part's `init` (a full lens solve) to read its frame extents |
| `prepare_rebuild_in` | 44 | each part's run checks the text again (~4 ms each) and builds it; the design part's `init` solves the lens again |
| `rebuild_now_in` | 0.6 | uses the build `prepare` tried |
| `draw_layers` in the event | 29 | `focusPlane` 17.6, `catalog` 2.7, `prescription` 1.6, `crossSection` 1.5, `spots` 1.3, `mtf` 1.0, the rest under 1 |
| `frame` | 28 | every view drawn again with nothing changed (0 patches) |

The 470 to 670 patches are mostly `spots` (440) and `crossSection` (181). Diffing them is cheap: the views' time is the package's own computation in the interpreter, mostly `focusPlane`. A preview solved the lens twice (`compose`'s extents and the rebuilt part's `init`), checked the text three times, and drew every view twice.

A probe of the run's own param input (`WorkbenchRun::input_now` with a run to the stamp) costs 33 ms. `Program::new_with_params` is 0.1 ms and finds no constant that reads the param (`Tried::Same`), so the param is set live and `step` solves the lens again. **A lens solve is about 30 ms natively, whichever path re-runs it.**

## What changed

1. **A preview keeps the composition** (`Inner::preview_text` in `live_bench.rs`, and `BenchRun::rebuild_now` in `live_bench/grips.rs`). A slider, a part's Control with `to:` and a Grip each write one literal of a part's chain. The run takes the written text as it took it before: a logged rebuild (`prepare_rebuild_in` then `rebuild_now_in`), so the log, the timeline and the picks replayed into an `Init` part (session 65) are unchanged. The text is not composed again: the run gets the composition in force. That drops one solve and one check.
2. **The commit is unchanged.** The release is the one `Commit` it was. The editor core applies it and sends the job of its text, which the session takes with `LiveBench::retext`. That path composes afresh and rebuilds, as any edit does (`crates/wb-core/README.md` already relies on that job; see its review row "a refused release has its preview taken out").
3. **A view is drawn again only when what it draws on moved** (`LayerPane::refresh`, `live_bench_layer.rs`). It skips the draw when everything the draw reads matches its last draw (`Drawn`): the text in force, the package files' version (`version_label`, a hash of their text, so a new set of files never reuses an old key the way a freed provider's address could), the panel's size, and the part's state (`same_value_zero`). A view's Program value, Controls and Grip marks follow from the text, and the Controls' picks are played into the state. The page's widths are not in the key: an answer re-solves the panel's held tree in `settle`, and a new size does the same in `resize`. Neither goes through `refresh`, and the held tree is the last one drawn. Tests: a resize, a measure answer and a package edit after a preview each leave the page the reference's (`preview_equals_commit.rs`); dropping the files from the key fails the package-edit test. A frame after a preview now draws nothing, and a view whose part the value does not reach is not drawn again.

Passed over: the run's param input as the preview. It needs no check and no re-init of the other parts, and would save about 8 to 12 ms natively. But a set param overrides the text's literal at every later rebuild (`Run::set_params`, kept by `build_epoch`). After the commit, a typed edit of that literal would do nothing. Making the preview a param input that the commit's rebuild clears is a log-semantics change to wb-run. It also covers only sliders, not a Control's or Grip's literal. A literal override in bench-eval (by span, like `new_with_params`) would cover all three, but that is the same log change plus a hot-path branch in `eval`. Both are worth less than the solve they leave in place.

## How a preview stays equal to the commit

`crates/wb-core/tests/it/preview_equals_commit.rs` replays each gesture's patches onto a model page (tags, attributes, properties and text, without node ids). The gestures are a slider (`sensor` on Lens Bench), a Control with `to:` (`rfront` on the camera workbench's front radius) and a Grip (Lens Bench's first cross-section handle). The test compares that page against a reference: the text the gesture began on, opened and shown alike, then given the committed text by `retext`. The pages must match while the gesture is held, after a frame, and after the release. The reference's page must also equal the same run drawn afresh (`show` again), so a view that a skipped redraw left stale cannot pass on both sides. A mutation that never draws a view again fails all three tests. A fresh open on the committed text is not the reference: the rebuild keeps the history the run had (the scene's focus line still holds the lens's first camera), which a new run does not.

The kept composition could differ from the commit's only in what `compose` reads from a part's value through its hooks: its clock, and its frame extents from `init`. During a preview, a part keeps the composition's extents and clock until the commit's job composes the text. For Lens Bench the page shows no difference (the tests above).

## Numbers

| | Native event | Native frame and measure | Wasm event (wasm-dev) |
|---|---|---|---|
| Before | 98 to 105 ms | 25 to 31 ms | 160 to 178 ms |
| After | 68 to 73 ms | 0 to 6 ms | 107 to 120 ms |

The wasm figures come from `node scripts/preview-cost/preview-cost.mjs`. It runs the editor core and the run worker as two instances of the `wasm-dev` build (`target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm`), sizes every panel, then times `liveevent` (an `INPUT` on each slider, 15 previews, two passes). Measure answers add about 0.1 ms (9 ms on the first pass). The page ships the release (LTO) build, which may be a little faster.

## What the 34 ms target needs

Not met: about 110 ms in the wasm. What is left is the computation the value really reaches. One lens solve is about 30 ms natively, and the design part's views about 27 ms, `focusPlane` 17 of that. Together that is about 57 ms natively, and about 85 to 90 ms at the wasm's ratio of about 1.5. No rebind can remove it. The levers, cheapest first:

1. **Run a workbench's part hooks on the compiled engine.** `LiveBench` starts its run with `RunOptions::default()` and no compiler. The single Program's run can play its hooks compiled (`EngineKind::Wasm`).
2. **Draw only a tab group's shown view.** Lens Bench shows 4 of its 10 views at a time. The core does not know which tab is shown, so this needs an ABI event from the page.
3. **The package's own cost.** `focusPlane` recomputes a through-focus sweep on every draw. That belongs to the example's code (`examples/lens-bench/packages/lensbench`), not the kit.
4. **One check for all parts.** Each part's run checks the whole text (~4 ms each).
