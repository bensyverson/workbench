# Workbench files in the page (leaf 4jWnye, part 1)

2026-12-07, wbpage62 (session 62). What the docs left open when a workbench file (kit/bench/WORKBENCH.md) runs in the Rust page, and what was decided. Stage 3's pieces (page Controls, `<part>.view.<view>` cells, `.stack`, extents) are not built; this is the stage-before-3 page (`[wb.page]`, `[wb.page-text]`) running in the dock.

## What was missing underneath

- **Package files never reached the run worker.** `Session::settle` sent `RunJob` with no `files`, and `run_job` and `Live` checked against an empty `MemorySources`, so any Program that used a package (every workbench file) did not check in the page. Now the job carries each package's modules (`Texts::run_files`, named `<package label>/<path>`), and `run_job`, `Live` and the composed run check against them (`wb_core::sources::sources_of`).
- **The page could not open packages.** `load_texts` existed in the core but no page code called it. `wb bundle --package <folder>` now writes each package's manifest and listed files into `wb-docs` with their `package`, and `boot.js` opens such a page through the new `load_docs` export (Rust reads the JSON list; no JS encoder of a Rust layout).

## Decisions

1. **Pane names.** A part's pane is the part's name; a generated view's pane is its word with the dot as the file writes it (`.controls`). The two can never collide (`[wb.bare-handles]` lets a part share a view's spelling). Passed over: `<part>.<view>` names, which only matter when stage 3 gives parts several views; they will be `<part>.view.<view>`, as the cell is written.
2. **A part's pane shows its `text` hook**, as `[wb.page-text]` says for the page before stage 3. The dogfood packages declare no `ui` views, so there is nothing else to draw yet.
3. **Generated views.** `.controls` and `.params` show the workbench's sliders (the only Controls before stage 3), `.text` every part's text, `.state` every part's state; `.readouts` and `.traces` get a pane that says they are not drawn yet. `.editor` and `.diagnostics` place the page's fixed panes.
4. **The tree as the default arrangement** (Ben's ruling 2026-12-07: every app view is its own pane). A row or column is a split with the file's shares; `.tabs` is one tile (a split inside tabs gives its panes to the tile, since a dock tile holds panes, not splits). The fixed panes the tree does not place join the editor's tile; when the tree places no editor, Editor, Run, Timeline and Diagnostics share a tile left of the tree at 35%. Passed over: putting the tree inside one Workbench pane (overruled by Ben's ruling) and leaving the editor out (a page without its editor is not a workbench). The person's arrangement still wins, stored per workbench file (`page::dock_key`).
5. **The tree crosses as data** (`wb_abi::PageCell` in `RunReport::page`, version 12): the editor core makes the layout, the run worker composes. Shares are thousandths in a `u32` so the report keeps `Eq`.
6. **A slider plays, it does not commit.** Moving a slider sends `Input::param` at T into the composed run; it is not written into the text, so a later edit's rebuild reads the text's value again. A Grip-style commit (the slider's literal rewritten in the file) is a follow-up; it wants the same choice the single Program's Controls made.
7. **An edit in place** is `WorkbenchRun::rebuild_now`; a text whose panes or tree differ, or whose composition changed (`Taken::NewRun`), is judged whole as a new run, as for a single Program.

## Found

- **wb-run: a rebuild in place drops a value wire's last value** on display pacing: after `objdist` moves to 2000 and an edit is taken in place, the lens keeps 2000 but the scene's lens input reverts to its start (focus 1.50 m). Probe: `crates/wb-run/tests/it/composed_rebuild.rs`, `red_probe_a_slider_moved_at_zero_survives_a_rebuild_in_place_in_every_part` (ignored until leaf zkfuhr fixes it).

## Evidence

Screenshots of the release core in WebKit (`sleepy shot`, 1400x800, on `6c1286e2` with the change): [the camera](2026-12-07-workbench-camera.png), [the camera after a slider input](2026-12-07-workbench-camera-moved.png) (sleepy's `--fill` reached the sensor slider, not objdist; the stage text redrew from the run), [the survey](2026-12-07-workbench-survey.png). Pages made with `wb bundle crates/bench-check/tests/fixtures/workbench/<camera|survey>/<name>.bench --package scripts/bench-wb-dogfood/kits/<kit>/packages/<p>...`: the camera shows design (10) beside a column of stage (3) and `.controls` (1), the survey a row of ground, `.controls` and log, each beside the editor's tile (Editor, Run, Timeline, Diagnostics). Tests: `crates/wb-core/tests/it/session_bench.rs`, `workbench_page.rs`, `session_views.rs` (the tree reaches the dock), `session_texts.rs` (files and docs), `crates/wb-abi/tests/it/page_tree.rs`, `crates/wb-cli/tests/it/bundle.rs`.

## The merge onto 6c1286e2

The ABI became version 12 (keys62 took 11). `open_from_docs` is a free function in `wb_core::texts`, since `Open` moved to `wb_abi::texts` and wb-abi has no JSON reader. A workbench's composed run does not join timeline62's timeline (the Timeline pane, `seek`, the `STALE_TIMELINE` refusal) or keys62's routing: those stay with the single Program's run for now. Core size: main was already 2,203,224 bytes gzipped, past Ben's 2.2 MB point; this leaf makes it 2,225,542.

## Left for stage 3

Page Controls (`page.out.<control>`, `.hide`, keys and S111, S119, S121, S129, S130), `<part>.view.<view>` cells (a part's `ui` views drawn through `live_render`), `.stack` with `hits` and placement by frames (S251, S405), extent words (S256), share edits through key paths; and the workbench's log tail, recovery, rewind and seek, which know only the single Program's run.

## Stage 3 pieces (leaf 4jWnye, part 2, wbpage63, session 63)

What is built: `<part>.view.<view>` cells, `.stack` with `hits` and frame placement, the page's Controls (automatic, `page.out.<control>` shared, `.hide`), S111, S119, S102 and S405/S251 cases, and a slider's range and value that follow the run. Spec: `kit/bench/WORKBENCH.md` `[wb.views]`, `[wb.stack]`, `[wb.page-controls]`. Evidence: screenshots [the camera](2026-12-07-workbench-stage3-camera.png) (lens cross-section and scene floor as two panes, the sliders and the `Slide` and `Look` Controls in `.controls`) and [the survey](2026-12-07-workbench-stage3-survey.png) (the rover's marker stacked over the ground, `hits: .none`, placed by the `.edge`; the Drive buttons; the tally's board), made with `sleepy shot` on `wb bundle` pages of `examples/workbench-page/`. Tests: `crates/bench-check/tests/it/modules_workbench.rs` (the handles), `crates/wb-workbench/tests/it/views.rs` and `page_controls.rs`, `crates/wb-core/tests/it/session_stage3.rs`.

Readings, each a decision:

1. **A view cell is a pane; a stack is one pane.** Ben's ruling (every app view is its own pane, the tree their default arrangement) holds for each `<part>.view.<view>`. A stack overlays views in one box, so it is the single cell that is one pane; its name is its layers joined by ` + `. Passed over: one pane a layer (a stack then is no stack). Un-park if Ben wants a stack's layers dockable apart.
2. **Handle and word names.** `<part>.view.<view>` has type `PartView` (`View` is the kit's record in `view`), `page.out.<control>` has `PageOut`, a wire's `from:` is the union `Source` (a bare `Out` or `PageOut` picks its case), `.hide` takes `In`, a layer is `Layer` (`<part>.view.<view>` bare, or `.over(view:, hits:)`), `Hits` is `.marked | .all | .none`.
3. **Which part declares a shared Control.** The first part, in `.part` order, among those a `page.out.<control>` wire plays that declare a Control of that name, else the first part that does; the others' declarations must equal it as written (S119 compares the text after `=`). The spec's finer rules (the part's own kept when only automatic) are reduced to: a part wired from the page loses its own Control for that input.
4. **Views read the part's state and the Program value of the text in force**, not a slider's live value: a slider the person moved is not in the Program value, so a view should read the state. A Grip in a workbench view is drawn and does not drag yet (no text edit of its own in the composed run). Panels (`-> Box`) are not drawn in the workbench page yet (a note says so).
5. **Placement.** A stacked layer's box is its frame's extent mapped through the path's scale and offset into the bottom view's extent (y up or down as the bottom's). Hits are CSS classes (`wb-hits-marked`, `-all`, `-none` in `web/host.css`); a marked element is one with `wb-grip`, `wb-drag`, `wb-control`, `wb-param`, `wb-edit` or a native control: the attribute names the lowering gives such elements were not checked in a browser.
6. **Sliders that commit to the text: left.** The discussion above wants the same choice the single Program's Controls made (a preview rebuilds with the literal written, a release commits one edit). The composed run's text is the whole workbench file, so the edit would have to land through `wb_core::live::Commit` on the right `param(...)` literal and then the in-place rebuild keep the moved slider: that depends on state63's rebuild work (a value wire's last value), so it should follow it. A Control's `to:` is the same seam (refused as unbuilt by the checker).
7. **A change to the page's Controls (`.hide` or a page wire) is a new run** (`WB003`), as a changed page tree is.

Found: `[land.units]` says a framed view's strokes stay pixels, but the lowering scales `strokeWidth` with the frame (a stroke of 3 in a 60 mm extent is 30 px); the examples use frame-unit widths. A 2-D view whose frame scales unevenly draws circles as ellipses (as the spec's stretch rule says).

Left for stage 3: keys (S121, S129, S130, and the page's key routing), `page.out["<part>.<control>"]`, the extent words `fit`, `stretch` and anchors (S256), a part with no views inside a tree (S405's last case), Controls with `to:`, panels and Grips in the workbench page, the bench in the timeline.
