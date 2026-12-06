# wb-panel: the panel solver

A panel is a tree of boxes that the kit lays out itself, so a program can say where every box landed and what does not fit, with no browser. This crate is [kit/panel](../../kit/panel/README.md)'s solver in Rust: the node kinds and props, `solve`, the problems with fixes tried on a copy, the report text, the pieces and the codes G001 to G009. No Bench, no DOM, no picture; it builds for `wasm32-unknown-unknown`. One dependency, `wb-base` (ordered maps, JSON values); no outside crates.

```rust
use wb_base::Value;
use wb_panel::{Monospace, inspect, report, ui};

let props = ui::props([("pad", Value::Number(8.0))]);         // a `Value`, as a layout writes props
let panel = ui::col(Some(&props), vec![ui::text("hello", None).into()]);
let inspected = inspect(&panel, 200.0, 100.0, &Monospace)?;   // boxes, mistakes and problems
let (lines, clean) = report(&inspected);                      // the text a preview prints
let plain = inspected.to_value();                             // plain data, as kit/panel's `inspect` returns it
```

Widths come through a trait the caller supplies: `Measure { width, unmeasured, breaks_around }`. `Monospace` is the CLI's bound (0.62 em of 11 px, 15 px lines, 1 em for wide and unknown characters, 1.37 em for emoji, so a measured face is never wider than it says). The page's measured widths are a second implementation, later (panel-page).

## API

| Item | Does |
|---|---|
| `ui::{row, col, grid, grid_row, tabs, text, button, slider, meter, space}` | the builders. Props are a `Value` (JSON), so a wrong prop is a G code on its node, never a refusal; a child is a `Child` (`Node`, `Null`, `Undefined`, or `Other(value)` for what is not a node). `text_value` and `button_value` take the string as a value too, for G001 |
| `pieces::{heading, badge, field, empty, list, table}` | the kit's pieces, with `Content`, `Column` and `Row` for what `field` and `table` hold |
| `solve(node, w, h, &measure)` | `Solved`: every box's place, each text's lines, and the tree's structural mistakes. `Err(CellError)` for a cell whose sides are not numbers from 0 to 1,000,000 |
| `inspect(node, w, h, &measure)` | `Inspected`: `solve`'s answer and the `problems`, each with a fix |
| `report(&inspected)` | `(lines, clean)`: the tree, the errors, the problems. No heading |
| `sends_of(node)` | every send of a tree with its path and a slider's range |
| `Solved::to_value`, `Inspected::to_value` | plain data in kit/panel's shape (what a page draws, what the goldens compare) |
| `codes::CODES` | G001 to G009 as `wb_base::Code`s |
| `Measure`, `Monospace`, `graphemes`, `text_width`, `wrap`, `truncate` | the measuring |

## Held to kit/panel

`scripts/parity/parity.js panel` runs kit/panel over 717 cases and writes `tests/golden/panel.json`: 207 written by hand (the trees that kit/panel's `solve`, `problems`, `report`, `pieces`, `limits` and `hostile` tests solve, and a case for each G code and each send shape; its picture tests and the load check's are not here) and 510 trees from two seeded generators: 360 whose cells are too small, so every kind of fix gets tried, and 150 with every prop in play (odd sizes, lines, sends, bars out of range, grids with rows of the wrong length) in cells down to 0 by 0. Each case is a tree written as data (the calls a layout makes on `ui`), a cell, and the JS answer: the solved boxes (whole when there are 40 or fewer, otherwise their hash), the mistakes, the problems with their fix lines, the report lines and `clean`, and `sends_of`. `tests/it/golden.rs` rebuilds each tree here and compares. `measure.json` holds 64 strings with their graphemes, widths, unmeasured characters and wraps and cuts at nine widths.

```sh
node scripts/parity/parity.js panel     # rewrite the goldens from kit/panel
cargo test -p wb-panel                  # golden.rs (the JS answers) and invariants.rs (the rules)
node scripts/parity/panel-tables.mjs    # rewrite src/tables.rs from V8's Unicode data (--check to compare)
```

## Invariants

kit/panel's README names these; each that carries over is a test in `tests/it/invariants.rs` (and holds in every golden case):

| Invariant | Test |
|---|---|
| what `solve` returns is plain data | `what_solve_returns_is_plain_data` |
| a mistake does not stop the solve; the bad prop is left out | `a_mistake_does_not_stop_the_solve` |
| a fix is offered only if solving with it adds no problem | `a_fix_is_offered_only_if_solving_with_it_adds_no_problem`, `a_fix_that_is_offered_clears_its_problem_and_adds_none` |
| with no such change the line says so and gives no number | `with_no_change_that_works_the_fix_says_so_and_gives_no_number_to_try` |
| each fix is true on its own | every golden fix line is the JS's, which tries each candidate alone on a copy |
| only the first 20 problem lines get a fix tried; `unmeasured` still gets words | `only_the_first_20_problems_get_a_fix_tried_and_unmeasured_still_gets_its_words` |
| no tree deeper than 200 boxes; G009; a gridRow is never what is replaced | `no_tree_deeper_than_200_boxes_is_ever_made`, `a_gridrow_is_never_what_is_left_out` |
| a node holds each child once | `a_node_holds_each_child_once` (the JS's `toJSON` rule, kept as storage) |
| one line for repeats; siblings print once only from four | `like_siblings_are_one_problem_with_every_path`, `the_tree_prints_siblings_once_only_from_four` |
| a path is `<type>/<type>[<index>]`, a null dropped, a cell named by its column | `a_path_counts_from_0_drops_nulls_and_names_a_cell_by_its_column` |
| a text is never wider than the solver says; unknown characters are listed | `a_text_is_never_wider_than_the_solver_says` |
| `fit` never wider than the parent; a row overflows, never squeezes | `sizes_fit_never_wider_than_the_parent_and_a_row_overflows_instead_of_squeezing` |
| the 8 px gutter; columns that fill a scrolling box overflow it | `a_scrolling_box_keeps_a_gutter_and_columns_that_fill_it_overflow` |
| a scrolling box needs a height (G005) | `a_scrolling_box_needs_a_height` |
| `fill` in a box sized by its content takes the content | `fill_in_a_box_sized_by_its_content_takes_the_content` |
| a cell that is not two sizes is the caller's mistake | `a_cell_that_is_not_two_sizes_is_a_mistake_of_the_caller` |
| every G code, with a text | `each_code_has_a_text_and_something_that_gives_it` |
| report: `clean` only with no error and no problem; no heading | `report_is_clean_only_with_no_error_and_no_problem` |
| `sendsOf` | `sends_of_names_every_send_with_its_path_and_a_sliders_range` |
| (new) widths are the caller's | `what_a_caller_measures_is_what_the_solver_uses` |
| (new) nothing observable depends on a hash order | `nothing_observable_depends_on_a_hash_order` (the `HashMap`s here only look up; each `HashMap` has its own random seed, so 25 runs of one tree say so) |
| (new) inspecting leaves the tree as it was | `inspecting_leaves_the_tree_as_it_was` (also: `inspect` takes `&Node`) |

**Dropped, and why**

- *`ui` throws for a builder it does not have, and asks `isPanelNode`.* Rust has no dynamic names, and a `solve` argument is a `Node` by type.
- *A value that cannot be written as JSON (a bigint, a function, a cycle) is a mistake on its node.* A `Value` cannot hold one.
- *A node as JSON holds each child once (`toJSON`).* A node here is not serialized; `Node` keeps a gridRow's cells and any other node's children, never both (see the invariant above).
- *`pieces.js` imports nothing, so a package can copy it.* A packaging rule of the JS file; the Rust pieces are functions of this crate.
- *The picture* (PNG, the 10x20 font, its 32-tab cap, `PALETTE`) and *`checkPanel`* (kit/view's load check) are not in this leaf: `preview` and `panel-page` take them.

## Where it differs from kit/panel

The goldens hold the strings and trees they list. A review (2026-12-06) also compared this crate with kit/panel on 7,000 random trees, on random strings from the main Unicode classes, and on every code point from U+0020 to U+30FFF alone (alone and before "-ab"); what it found is fixed and in the goldens, and these are the differences left, all in text:

- **Grapheme clusters and Unicode properties are approximated, not UAX 29.** `src/tables.rs` is generated from V8's `\p{Mn}\p{Me}\p{Cf}`, `\p{Mc}`, `\p{Emoji_Presentation}`, `\p{Extended_Pictographic}` and the scripts the solver cannot place, so classification matches V8's. The clustering itself is: marks, spacing marks, ZWJ, ZWNJ, emoji modifiers and tags stay with their base, unless the character before is a control or a format character other than a joiner or a prepend; a ZWJ joins a pictograph (`ExtPict Extend* ZWJ`) to the next; two regional indicators pair when they touch; CR LF is one. Hangul jamo sequences, Indic conjuncts (GB9c) and prepended marks are not clustered the way `Intl.Segmenter` does, so `unmeasured("हिन्दी")` lists different pieces (the characters are unmeasured either way).
- **No NFD table, but its one effect is carried.** A cluster's base is the first code point of its decomposition in kit/panel; here the base is its first code point, and `NFD_INTO_COVERED` and `NFD_OUT_OF_COVERED` (generated, with `COVERED` read from measure.js) list the 231 characters whose decomposition starts on the other side of the covered ranges: Greek Extended, the Ohm, Kelvin and Angstrom signs, the not-equal signs, U+01EF, U+0374. Only the covered test uses the base, so the tables are complete for it.
- **A hyphen breaks a line after a letter or digit by Rust's `is_alphabetic` and `is_numeric`,** which are `\p{Alphabetic}` and `\p{N}`; JS uses `\p{L}\p{N}`. They differ after a mark that is alphabetic (a Devanagari vowel sign, U+0903). They also differ after any letter outside the BMP, where JS is the one that is wrong: V8 does not match `/[\p{L}\p{N}]-$/u` there (filed with the kit issues).
- **`trimEnd` trims `char::is_whitespace` except U+0085, and U+FEFF**, as JS does.
- **A prop nested more than 1,000 deep is written as "a value that cannot be written as JSON"** in a message or a report line, where JS writes it out up to a depth V8 allows. The other recursions over a `Value` (clone, drop) are wb-base's and are not bounded here.
- **A fix that raises a size past 1,000,000 is never offered here.** kit/panel offers it (and `ui` would refuse the result as G003); filed with the kit issues, and a case for it waits for the fix.

## Codes

| Code | When |
|---|---|
| G001 | wrong arguments: props not an object, no string, a grid with no columns, tabs whose labels do not match, a bar without `min`, `max` or `value` |
| G002 | a prop the node does not take |
| G003 | a wrong value, or numbers that disagree |
| G004 | a color literal |
| G005 | `scroll` on a `fit` box |
| G006 | a send that is missing or not one of the shapes |
| G007 | a child that is not a node or `null`, a `gridRow` outside a grid, a row of the wrong length, a header row after another row |
| G008 | two children of one box with one key |
| G009 | boxes more than 200 one inside another |

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-panel --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

## Traps

- **`src/tables.rs` is stale after a Node upgrade** → it is generated from V8's Unicode data; regenerate with `node scripts/parity/panel-tables.mjs` and read the diff, then regenerate the measure golden. (confirmed 2026-12-06)
- **A props object written in another order changes a report line** → props print in the order given and a fix changes one in place; `Value::object` and the JSON reader keep order, `canonical` sorts, so never feed a case through `canonical`. (confirmed 2026-12-06)
- **A test builds a `Value::Object` and compares it with `==` and fails on key order** → compare `canonical(&v)`, as wb-base says. (confirmed 2026-12-06)
