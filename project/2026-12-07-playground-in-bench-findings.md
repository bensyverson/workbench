# The language playground as a Bench workbench: findings

*2026-12-07, leaf `IM6MxK`, agent pg65; merged onto main `6e2b4403` by pgmerge66 (view gestures folded into panel65's path, Export tab replaced by the `export` action; the screenshots below predate that merge and show the Export tab). Built at `0fa06680` plus this leaf's changes. The page: `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `wb bundle examples/playground/playground.bench --package examples/playground/packages/langplay --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out <page.html>` (a debug `wb`; 9.6 MB, the release core 6.98 MB), opened from `file://` in `sleepy` (headless WebKit, 1400x900); clicks are `sleepy eval --file` scripts that dispatch `click`, typing in shot 8 is `sleepy press --text` (real keystrokes). The tests: `cargo test -p wb-core --test it playground` (25 tests with the older `live_actions_peg`; the new ones are in `playground.rs`, `playground_page.rs`, `playground_complete.rs`). The golden: `node scripts/parity/parity.js playground` (`--check` compares).*

## What it is

`examples/gallery/playground/` (the JavaScript PEG playground, 23 items in `COMPLETE.md`) rewritten as a Bench workbench that plays in the Rust page: `examples/playground/playground.bench` (one part, 9 views, an `export` action and a page tree) and `examples/playground/packages/langplay/` (19 modules of 54 to 376 lines, listed in `wb-package.json` `modules`; the six starter grammars and `languages.json` are the package's data files, read by `file` constants).

| Module | Holds |
|---|---|
| `peg.bench`, `grammartoks.bench`, `grammar.bench` | the PEG engine (a port of `crates/bench-eval/tests/ports/peg.bench`, with line numbers kept for diagnostics), the grammar's tokenizer and its reader and checks (undefined rule, unclosed literal or class, backwards range, duplicate rule, left recursion with its path, a repeat of nothing, an unused rule as a warning) |
| `tree.bench`, `analyze.bench` | the flat tree, owners, legend, rows, colored segments, the chosen node; `analyze`, the one function the run calls |
| `evalkit`, `calc`, `calccode`, `lispvals`, `lisp`, `json`, `logic`, `bf` (`.bench`) | the five evaluators, the calculator's stack code, the Lisp's values and built-ins |
| `starters.bench`, `state.bench`, `langplay.bench` | the catalog (`file`s and `name Lang from catalog.languages[].id`), the state and what a person can send, the builder, `language` and `ui` blocks |
| `look.bench`, `treeview.bench`, `panes.bench` | the nine views (bar, grammar, source, tree, source map, result, errors, rules, help) and the palette |

The state is the run's: the grammar, the source, the language and example, the tree's depth and folding, the chosen node and the parse budget all live in it and change by the Controls' records (a Program may also bring `.grammar("...")` or `.source("...")`). A language is picked by a bare name the catalog declares (`Play().language(calc)`), so a typo is the checker's refusal with the nearest name.

Screenshots (`project/2026-12-07-pg65-*.png`): [1 open](2026-12-07-pg65-1-open-calc.png) (the calculator's first example, every pane drawn), [2 tree click](2026-12-07-pg65-2-tree-click.png) (a tree row marks `area` in the source map), [3 parse error](2026-12-07-pg65-3-parse-error.png) (where, what was found, what could come next, the caret), [4 grammar edited](2026-12-07-pg65-4-grammar-edited.png) (a grammar typed in the box: undefined rules by line, the page keeps working), [5 rules tab](2026-12-07-pg65-5-rules-tab.png) (statistics and the step budget), [6 budget](2026-12-07-pg65-6-budget-gave-up.png) (the budget set to 100: "stopped", 100 of 400,000 steps), [7 JSON](2026-12-07-pg65-7-json.png) (a trailing comma), [8 typed](2026-12-07-pg65-8-typed-logic.png) (` & q` typed by real keystrokes into the source box: the tree, the map and the truth table follow).

## COMPLETE.md, item by item

Evidence is a test (in `crates/wb-core/tests/it/`) or a shot. "JS golden" is `playground.json`: 135 cases (all 37 examples, view settings, empty and blank texts, CRLF, tabs, emoji, long lines, each grammar mistake, each evaluator message), whose `analysis` and `text` the Bench playground gives field for field, but for 6 cases the host's limits change (below).

| # | Verdict | Evidence |
|---|---|---|
| 1 starters | met | `playground_complete::several_starter_languages_each_load_their_own_grammar_and_source` (six, each its own grammar); shots 1, 2, 7, 8 |
| 2 examples that teach | met | `every_language_lists_three_or_more_examples_and_the_broken_ones_fail_where_the_note_says` (12 broken examples fail as their notes say; 37 examples, every one has a note) |
| 3 a way back | met | `a_pick_restores_the_text_after_experiments_...`; page: `a_click_on_a_tree_row_marks_the_source_it_covers_and_a_starter_restores_the_text` |
| 4 cheat sheet | met | `playground::every_view_of_every_starter_and_example_passes_the_render_check` reads the Help view's text (notation, silent rules, limits) |
| 5 grammar takes effect at once | met | `the_grammar_and_the_source_are_text_each_change_of_which_parses_again`; page: `typing_in_the_grammar_box_takes_effect_at_once_...`; shot 4 |
| 6 every keystroke reparses | met | page: `typing_in_the_source_box_parses_again_at_every_keystroke_...`; shot 8 (real keystrokes) |
| 7 grammar mistakes by line, page keeps working | met | JS golden (20 mistake cases, messages equal to the original's); page test (bad, then mended, then an unused rule as "usable, 1 warning") |
| 8 tree depth and folding | met | `the_tree_shows_as_deep_as_the_depth_says_and_folds_chains_of_one_child` |
| 9 click a node, see its source | met | `choosing_a_node_marks_exactly_the_source_it_covers_...` (Sum marks the whole sum, a number only itself, a piece names its node); page click test; shot 2 |
| 10 colored by the grammar | met (in the source map) | `the_source_is_colored_by_the_innermost_rule_...` (numbers and names differ); shots 1, 5, 8. The coloring is in the map, not in the editable box: the same limit as the original (G4 of its report, gap 5 below) |
| 11 parse errors say where and what | partly | `a_parse_error_says_where_what_was_found_...` and shot 3: line, column, the line, a caret, what was found, what was expected, the place marked in the map. Not inside the editable box (as 10) |
| 12 silent rules | met | same test as 10 (no `_` node, no `_` in the legend; `_` still runs) |
| 13 statistics | met | `the_statistics_count_steps_memo_hits_and_each_rules_calls_hits_and_matches`; shot 5 |
| 14 evaluation | met | `each_language_with_an_evaluator_says_what_its_program_does_and_run_errors_are_not_parse_errors` |
| 15 compiled form | met | same test (the calculator's `PUSH`/`POW`/`MUL`/`ADD`/`PRINT`), JS golden |
| 16 no evaluator, or one that no longer fits | met | `a_language_with_no_evaluator_or_a_grammar_the_evaluator_no_longer_fits_...` |
| 17 empty texts | met | `an_empty_source_a_blank_one_and_an_empty_grammar_each_give_a_clear_message`, JS golden |
| 18 awkward text | met | JS golden: CRLF, tabs, emoji in a source, in a string, a 400-term line, a long error line; each error position equal to the original's |
| 19 runaway work stops with a message | met, with other numbers | `runaway_work_stops_with_a_stated_budget`: the parse (a budget a person can lower: "gave up after 100 steps"), Brainfuck (200,000 steps), Lisp (calls nest too deeply), calculator recursion, nesting. The limits are the host's, not the original's (gap 6) |
| 20 switching clears stale state | met | `a_pick_restores_the_text_...` and the page click test (the chosen node is gone) |
| 21 export | met | the part's `export` action is a button of the workbench page's Run pane (`eda3054c`), pressed and saved as one JSON file by `playground_page::the_export_action_is_a_button_of_the_run_pane_and_saves_...`. The Export tab pg65 built as a stand-in is retired |
| 22 a model can read the screen | met | `the_part_describes_the_screen_to_a_model_in_a_few_lines`; the JS golden holds the original's `text(state)` for all 135 cases |
| 23 checks clean | met | `fixture()` asserts `wb check` clean and the composition clean; every view of every example passes the render check (407 draws, no finding); every example reaches the outcome its note states (item 2's test) |

## Differences from the JavaScript playground

Each is held by a test, and none is an unexplained difference in an answer:

- **The step budget is 400,000 (the original's 3,000,000)** and a person can set it (the Rules tab's "step budget" box, an addition): one host budget of 10,000,000 steps covers a whole call of `step`, and a parse step costs several. The message says the number in force.
- **Nesting.** The host's call depth is 372 (`Budget::default`). The calculator parses 26 nested parentheses, JSON about 50 arrays, Lisp about 110 calls; the original follows about 600 (its message "nested too deeply"). The playground says "the source nests too deeply: the parser can follow only about 360 calls at once" (parse), "the program is nested too deeply to evaluate" and "function calls nest too deeply" (the calculator), "calls nest too deeply (about 110 deep; ...)" (Lisp, whose message said "more than 200 deep"). The golden marks these cases `edge`; the test accepts them only when the Bench message is the stated one.
- **A better answer:** a class over characters past U+FFFF (`[😀-🙏]`) is read by code points; the original reads UTF-16 units and says the range "runs backwards". A Lisp built-in called with too few arguments (`(car)`) says it needs a list; the original throws a TypeError. Neither is in the golden (the first cannot be: the original's answer holds a lone surrogate).
- **Added:** the step budget box.
- **Not ported as such:** the `export` action's file is the same JSON; the page's `Download` is the page's.

## Bench and page gaps

Fixed at the source (each with a red test first, except where noted):

1. **A package's data files did not reach the page's run.** `Texts::run_files` listed only `.bench` modules, `sources_of` made every file a module, and `OpenDoc` did not serve `data_file`/`data_glob`, so any `file` constant stopped the page's views with `WB001 DataFile ... the host did not serve this file` (seen in the first browser run). Fixed in `texts.rs`, `sources.rs` and `run.rs` (`Texts::run_files` gives Module, Data and Other files; `sources_of` partitions by `.bench`; `OpenDoc` forwards). Tests: `playground_page::the_open_workbench_hands_the_run_its_modules_and_its_data_files`, `a_package_with_data_files_opens_its_views_in_the_page`. `crates/wb-core/README.md` said "a data-file edit does not reach the run yet"; corrected there. (`DATA_EXTENSIONS` in `texts.rs` lacks `peg`, so a `.peg` file is `Role::Other`; harmless.)
2. **A native control a view plays showed nothing.** `play(<input>, <value>)` set no value: `live_render::show`'s `value_of` read only `bind`. A text box was empty and a slider at its middle. New `wb_ui::control_input::play_shows` (a text as it is, a number or a bool as `{}` prints it; `shows` holds the typed value, not the string `view.bench`'s doc says), used there. Test: `playground_page::the_boxes_a_view_plays_show_the_grammar_and_the_source_the_state_keeps`. A checkbox's `checked` is still the view's to write (`[attr.input]`); the playground does.
3. **A workbench page played none of a plain view's `send` and `play`.** Main's panel path (`LayerPane::route`, `PartControls::play_in`/`for_panels`, `live_bench/panel_play.rs`) served panels only. pg65 first wrote a second path (`view_gesture_event`, `PartControls::view_event`/`headless`); the merge with `6e2b4403` deleted it and folds the cases into panel65's: `LayerPane` keeps the part's Controls for a plain view too and routes over either, `Inner::view_play` (in `panel_play.rs`) plays a routed Control for a plain view, tried before `bind_event` (which swallows every `INPUT`), and a part's Controls exist for any layer, not only panels. Tests (unchanged from pg65's, red first then): `playground_page::typing_in_the_source_box_...`, `typing_in_the_grammar_box_...`, `a_click_on_a_language_...`, `a_click_on_a_tree_row_...`. **Left:** a `set` or `bind` gesture is its own path (`bind_event`).

Worked around, for the next leaf to take:

4. **Actions of a workbench's parts** were not offered when this was written; `eda3054c` added them (`LiveBench::actions`, `action_slice`), so the playground uses its `export` action and the stand-in Export tab is gone.
5. **A Control on a union port cannot be played.** `modui::event_inputs` takes only `[Record]` parameters of `step`, so `control source = ...` on a case of `act: [Act max 16]` is `A085` ("plays no Event input of `step`") although `[port.union]` makes one input per case. Worked around with one record input a Control each and a fixed order within an instant (pick, grammar, source, select, depth, fold, budget); an edit and a pick sent in one instant are ordered by that rule, not by the person's, which `[port.no-shared-order]` warns of. The smallest change: `event_inputs` also yields each case of a union list, with a record type made from the case's fields.
6. **The host's budgets shape a recursive language's limits.** 372 calls and no tail calls (the PEG parser, the tree walks and the Lisp are recursive), 10,000,000 steps and 10,000,000 cells per call. The playground counts its own frames (`MAX_FRAMES` in `peg.bench`, `calc.bench`, `lisp.bench`, `json.bench`, `logic.bench`, `bf.bench`, `calccode.bench`) so a deep source is a message, not a trap that would stop the run (a trap in `step` stops the run, N015, and the views keep the last good state). A longer chain wants either a larger `Budget::default().depth` for hooks (`wb-run/src/run.rs`) or an iterative parser.
7. **No marks inside a text Control** (the original's G4 and G6): the error place and the coloring are in the source map, a read-only copy. Unchanged by the rewrite.
8. Small friction met writing it, none blocking: no empty map literal `[:]` (`[]` with a known type); no `padEnd` or case conversion (written by hand in `evalkit.bench` and `json.bench`); a string cannot hold a bare `{` (`\{`); `wb bench format` reflows an argument list, so a scripted edit of a formatted file needs its patterns re-read; `wb package hash` writes `modules` on one line; text is UTF-16 in the page and code points in Bench, so `peg.bench` keeps units (`piece`, `unitsOf`) as the ported runner did.
9. **Seen on the way, not mine:** `wb check examples/workbench-page/survey/survey.bench` fails (`K006`, the packages' hashes are stale, then `A034`, `A073` from the package that did not load). `wb package hash` on each package fixes it.

## Decisions

- **The state holds the text** (the grammar and the source change by Controls' records; the Program only picks the starter and may bring its own text), over writing each edit into the workbench file's literals (`.text(to: ...)`): a grammar is multi-line text and the file would hold it as one escaped line; the run's log and the timeline keep every edit; the page's text editor stays a three-line file. Pick this: `Play().grammar("...")` instead when the grammar should live in the file. Un-park the other when write-back of multi-line text reads well.
- **One record input a Control, in a fixed order** (gap 5), over one union port.
- **A catalog as data files and a `name` kind**, over Bench constants: the `.peg` files are the grammars as the original keeps them (`wb-package.json` `files`), and a Program's language is checked.
- **The parity golden holds the JavaScript's `analyze` and `text(state)`** and the Bench playground is compared field for field, over hand-picked assertions only: 135 cases cost one 900 KB JSON file (long lists are kept as a digest).
- **The page tree puts the editor at one share of five**, so the panes have the room; a person's own arrangement wins as ever.

## Not measured

How long a keystroke takes in the page: the screenshots followed a keystroke with no visible wait, and `wb bench run analyze` on the calculator's first example takes 30 ms native (debug). No timing was taken in the wasm.
