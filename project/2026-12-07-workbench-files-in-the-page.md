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
