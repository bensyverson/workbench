# "Fully functional" evidence: Lens Bench and the FM fixture in the Rust page

*2026-12-07, leaf `eWoDnA`, agent inv64. Built at `f043a932`: `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `cargo run -p wb-cli -- bundle <file.bench> --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out <page.html>` for `examples/lens-bench-live/lens.bench` and `web/test/fixtures/fm.bench` (the release build, 8.9 MB pages). Opened from `file://` in `sleepy` (headless WebKit) at 1400x900; typing is `sleepy press --text` (real keystrokes), the rest `sleepy eval --file` scripts (the harness refuses a string run through eval). The release wasm gzips to 2,229,992 bytes (`gzip -9 -c`), recorded in `crates/wb-wasm/SIZE`.*

## Lens Bench (clock none: no transport)

| Shot | Shows |
|---|---|
| [1 open](2026-12-07-ewodna-lens-1-open-no-transport.png) | the page after load: Editor, the three views, Run, Timeline, Diagnostics ("No findings."); the status line says "ok  after 0 inputs", no "T" |
| [2 diagnostic](2026-12-07-ewodna-lens-2-diagnostic.png) | `let SPLIT: f64 = 0.69 +` typed: "1 finding", `Diagnostics (1)`, `lens.bench 23:1 E001 Unexpected 'fn'; expected an expression.`, the views keep the last good run |
| [3 undone](2026-12-07-ewodna-lens-3-undone.png) | the Undo button: the text is whole, "No findings.", Redo enabled |
| [4 edited](2026-12-07-ewodna-lens-4-edited.png) | the first surface's radius typed from 61.5 to 75: the prescription row, the focal length (107.68) and the section changed; status "ok" |
| [5 Grip commit](2026-12-07-ewodna-lens-5-grip-commit.png) | the radius handle dragged and released (synthetic pointer events): the text now says `radius: 84.0`, the prescription and focal length (116.81) follow, status "after 2 inputs" |
| [6 debugger](2026-12-07-ewodna-lens-6-debugger-ray.png) | the Debugger tab (from the Views menu), `hook init` picked, the slider at step 644: `traceRay 140:8 p.x * p.x + p.y * p.y = 126.5625`, a ray's out-of-aperture test, with the value of every sub-expression; the line is marked in the Editor |
| [7 no timeline](2026-12-07-ewodna-lens-7-no-timeline.png) | the Timeline tab: "This run has no timeline: it changes only when an input arrives or the text is edited." No Pause, Step, Resume or scrubber |

**Download package** is greyed on Lens Bench (a single file has no package), as every shot shows; **Download page** was clicked once and the page went back to a freshly drawn state in the headless browser (a headless run cannot take a download, so no file was seen). The package download is held by tests: `crates/wb-core/tests/it/session_downloads.rs` (`download_package_offers_the_bundle_of_the_shown_files_package_under_a_tag`), `downloads.rs`. The actions (Export CSV, Tidy radii, Cancel, the H012 refusal) were pressed by Ben in a browser: leaf `XbeuRt`'s notes.

## The FM fixture (clock `tick`: timeline)

| Shot | Shows |
|---|---|
| [1 playing](2026-12-07-ewodna-fm-1-playing-timeline.png) | after the "Click to start" gesture: the Timeline tab with Pause, Step, Resume, a scrubber and "T 10.907 s", the status line "T ..., 0 underruns", the Keyboard control (keys 48 to 72) |
| [2 scrubbed back](2026-12-07-ewodna-fm-2-scrubbed-back.png) | a `let SILENT` edit (0.0005 to 0.0009) was made at about T 17 s; scrubbed back to T 4.00 s: the editor shows 0.0005 again, Undo is disabled and Redo enabled (the undo steps at T are the edits at or before it), "T 4.000 s of 28.325 s (paused)" |
| [3 played forward](2026-12-07-ewodna-fm-3-played-forward.png) | sought to 22 s and resumed: the text says 0.0009 again, status "T 29.08 s, 0 underruns", Undo enabled |

**Keys** are not visible in a shot: the fixture draws no key state, and a key is heard, not seen. A pointer event on key 60 was sent and the run kept playing; the proof is the tests: `live_keys.rs`, `session_stage3.rs` (`a_key_plays_the_workbench_part_that_declares_it_and_a_blur_lets_go`, `a_quick_tap_of_a_key_moves_the_rover_one_tick`), `live_audio_fm.rs`. **Audio out** was heard by Ben in a real browser from `file://` with 0 underruns (leaf `hWZ0LG`); headless gestures do not prove sound and this does not claim it (the status line's "0 underruns" is the page's own count).

## Tests over wb-core, by piece of criterion 13O

| Piece | Tests (`crates/wb-core/tests/it/`) |
|---|---|
| editing, undo, redo | `session.rs` (`an_edit_is_applied_in_utf16_units_and_a_bad_range_is_refused`, `undo_returns_the_step_and_loading_a_document_clears_the_history`), `session_keys.rs`, `texts.rs` |
| diagnostics | `session.rs` (`findings_show_in_the_frame_and_the_list_and_the_checker_adds_its_own`), `session_texts.rs`, `panes.rs` |
| a Grip commit | `commit.rs`, `live_review.rs`, `live.rs` |
| Download package | `session_downloads.rs`, `downloads.rs`, `session_actions.rs` |
| the debugger | `debugger.rs`, `session_debugger.rs` |
| the timeline on a clocked workbench | `session_timeline.rs` (scrub back shows the earlier text with that moment's undo steps; `the_status_line_says_t_in_seconds_and_when_the_run_is_paused`) |
| no transport on a clock-none workbench | `session_timeline.rs` (`a_run_on_the_demand_clock_shows_no_transport_and_sends_no_step`, `a_run_with_no_timeline_says_after_n_inputs_and_has_no_transport_or_scrubber`), `session_bench.rs` (`a_workbench_with_clock_none_says_after_n_inputs_and_one_on_a_display_clock_says_t`) |

## What the shots showed that is wrong

- The Debugger's by-line table lists lines (283, 233) that are not where the steps are, the result line shows a record value as `{116.8, ...}` without field names, and the step counter says "step 644 of 20000 (cap 20000, cut: 28433 ran in all)": a trace that stops at the cap. These are the Debugger step and budget leaves' (dbg64).
- Scrubbing the FM fixture forward does not move the status line the instant the slider is set (it lags the seek by about a second). Nothing in the text was wrong at rest.

## Criteria

13O: met for the shots and tests above, with the two limits named (Download package is greyed on a one-file workbench and held by tests; keys and sound are not visible headless). pX7: the table is in `crates/wb-core/README.md`, "kit/core's invariants here"; two tests were added (`tests/it/kit_core_invariants.rs`), no red probe is open.

**Retired from the slice:** nothing. The Run pane's function picker and result are still the way a file with no live Program shows a function (the second shot of Lens Bench says "This file has no function without parameters to run."), so they are not dead.
