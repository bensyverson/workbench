# Lens Bench in Bench: findings

*2026-12-07, leaf `dzJcwU` (parent `cdl9Bs`), agent lens65. What building the core of Lens Bench as a Bench workbench
showed about Bench and the Rust page: what it made harder, what it made easier, what was fixed at the source and what
is still a gap. Built at `f6507847` plus this leaf's branch. Evidence: `cargo test -p wb-core --test it lens_bench`
(17 tests in `crates/wb-core/tests/it/lens_bench.rs`, `lens_bench_optics.rs`, `lens_bench_fixture.rs`) and the page
built with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then
`wb bundle examples/lens-bench/lens-bench.bench --package examples/lens-bench/packages/lensbench --package examples/lens-bench/packages/scene --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out <page.html>`,
opened from `file://` in `sleepy` at 1600x1000.*

## What was built

`examples/lens-bench/`: a workbench file (`lens-bench.bench`: a double Gauss wired as a camera into the stage 4
dogfood's scene, three sliders, the page tree) over two packages: `packages/lensbench` (eleven modules, five starting
designs, five refusals; [its README](../examples/lens-bench/packages/lensbench/README.md) maps the modules, their pub
surfaces and where a later module plugs in) and `packages/scene` (copied from `examples/workbench-page/camera`). The
optics are a port of the JS reference's `optics/*.js` (geometry, paraxial, trace, aiming, setup, spot vignetting).

| Shot | Shows |
|---|---|
| [1 workbench](2026-12-07-lens65-1-workbench.png) | the page after load: the cross-section (six shaded elements, the stop at f/2.0, the image plane and sensor, three fans), the prescription with typed inputs, the readouts, the catalog, the sliders and the two choice Controls |
| [2 refusal](2026-12-07-lens65-2-refusal.png) | the workbench with `stop: true` taken off: `noStop the lens has no aperture stop` with its tip, underlined at the part's chain |
| [3 bad design](2026-12-07-lens65-3-bad-design.png) | f/1.4 at 1.5 m with an unknown glass: the f-number line says how far the lens opens, dashed (vignetted) rays, both problems listed by surface, the `unknownGlass` warning underlined |
| [4 controls and typing](2026-12-07-lens65-4-apsc-fdc-typed.png) | APS-C and F, d, C picked, then 90 typed as surface 1's radius: the text says `radius: 90.0`, Undo is live, EFL 101.21 (and the picks are lost: gap 9) |

## COMPLETE.md items in scope

| Item | | Evidence |
|---|---|---|
| 4 prescription table, glass catalog | **partly** | radius, thickness and semi-diameter are number inputs bound to the text (`a_number_typed_in_the_prescription_table_is_written_into_the_workbench_text`, shot 4); 36 glasses with nd and vd (`the_glass_catalog_holds_at_least_25_glasses_with_nd_and_vd`); each row shows its glass's nd and vd. A glass is **chosen by typing its name or code**: the catalog view lists them and shades the ones in use, but a click cannot write a string (gap 1) |
| 5 working f-number, how far it opens | met | `the_double_gauss_at_close_focus_and_too_wide_an_f_number_matches_the_js_optics_and_says_so`: "f/1.40 is wider than this lens opens: the stop is fully open at f/1.60"; shot 3 |
| 6 sensor formats, any diagonal | met | the `format` choice Control (one click, five formats and custom) and the `sensor` param: `a_sensor_format_pick_sets_the_diagonal_and_the_field_of_view_follows`, the triplet on APS-C against JS; shot 4 |
| 7 object distance, image plane, magnification | met | `the_object_distance_moves_the_image_plane_and_sets_the_magnification`; JS values at 1500 mm and 400 mm. The slider is linear (gap 5) |
| 8 one wavelength or three | met | the `waves` choice Control: `one_wavelength_or_three_are_traced`; shot 4 |
| 10 cross-section | met | `the_cross_section_shades_elements_and_draws_the_stop_the_sensor_and_three_fans` (a polygon per element shaded by nd, the stop text, the image plane, 7 rays in each field's ink, a dashed vignetted ray on the triplet); shots 1, 3 |
| 11 readouts | met | EFL, BFL, track, entrance pupil, f-number, working f-number at close focus, FOV diagonal/horizontal/vertical, magnification, vignetting per field, axial color: against the JS optics within 1e-6 on the double Gauss (infinity f/2; 1500 mm f/1.4) and the triplet (infinity; 400 mm APS-C) |
| 18 five starting designs | met | `examples/{singlet,achromat,triplet,sonnar,double-gauss}.bench`, the Run pane's presets; `the_five_starting_designs_build_and_trace`, `the_packages_tests_pass_every_example_and_refusal` |
| 21 a bad design never crashes | met | `a_bad_design_says_what_is_wrong_and_where_and_never_stops_the_run`: unknown glass, crossing surfaces, a sphere short of its edge, TIR, diverging, afocal, each a note naming the surface; the check's warnings reach the page (shot 3) |
| 22 mistakes refused with a message and fix | met | `each_mistake_in_the_text_is_refused_with_a_message_and_a_fix` (noStop, curvedStop, missingThickness, A064 for a missing param, tooManySurfaces) and in the page (`a_designs_check_problems_reach_the_pages_findings_at_their_place`, shot 2) |

## Fixed at the source (each red first)

1. **A package could not list a refusal by its language's own problem code.** wb-package took only registry codes
   (`L004`), though MODULES.md `[check.code]` makes a `check` case's name the code. Now an identifier starting
   lowercase is a code too (`crates/wb-package/src/manifest.rs`; the old test's `"l004"` refusal now passes, as a
   well-formed case name).
2. **The package Tests row checked a case against every other case's file as a module, and never built.**
   `PackageTests` handed the checker the other examples and refusals as modules (their errors were filtered, so it
   went unseen) and ran only the checker, so a `check` refusal could never pass and an example its `check` refuses
   passed. It now loads the manifest's `modules` alone and builds a text the checker takes (`package_tests.rs`).
3. **A `check` refusal never reached the page.** A Program its language's `check` refuses opened no run and the page
   said "No findings" (alone or as a workbench's part), and `check` warnings were dropped. `build_findings.rs`: the
   warnings ride with a run's findings (`Live`, `LiveBench`) and a refused text's problems go to the report at their
   place when no run opens (`session_run.rs`).
4. **A bound number input showed nothing when its target had no range** (the thickness column): the value came from
   `slider_state`, which needs both ends. `wb_ui::grips::bound_value` reads the literal alone (`live_render.rs`).
5. **A view's bound input did nothing in a workbench file's page.** `LiveBench` routed Grips and sliders but not
   `bind`: its `CHANGE_VALUE` now writes the literal, puts the text in force and commits one edit
   (`live_bench/grips.rs`, `bind_event`).
6. **A workbench pane's panel was 160 px tall whatever its pane** (`.wb-bench-pane` sat between the pane and the
   panel); `web/host.css` gives it the pane's height, as a single Program's panel has.

## Gaps left, with the workaround used

> **Corrected 2026-12-07 (leaf `cpyrDm`, agent lensctl65): gaps 1, 8 and 9 are fixed.** A bound input and a `set` write a text or an enum member as the target's own literal (`wb_ui::control_input::literal_for`, `RunHost::literal_of_field`), on a workbench page and a single Program's; Lens Bench's prescription opens the catalog under each element's glass and a click writes the name ([shot](2026-12-07-lensctl65-1-glass-pick.png)); the Controls' picks are played again into a part whose state a rebuild derived anew (`LiveBench::replay_picks`); a choice's radios are one group with readable labels. The tests are `crates/wb-core/tests/it/lens_controls_gaps.rs`. The entries below are as first written.

1. **Only numbers can be written into the text** by a Grip, a bound input, a `set` or an action's edit
   (`bench-eval/src/writeback.rs`, `Literal::{F64, Int}`; the known red probe
   `review_control_to_probes.rs`). A glass (a string) cannot be picked from the catalog. Workaround: type it. The
   smallest change: a `Literal::Text` and an enum member literal through `write_place` and the hosts' `write`.
2. **A `language` block must sit in the file that declares its builder** (A067), and **`site` is refused outside
   that file** (A070, though only `check` calls the function). With import cycles refused, every module that reads
   `p: LensBench` would have to live in that one file. Workaround, which became the seam: the modules take the lens as
   plain data (`Design`, `[Surface]`), `check` makes the sites and passes them in, and the `ui` block (which may sit
   in its own file) imports everything. Worth keeping as the pattern; the A067/A070 limits are worth lifting.
3. **A frame tag on a record field is refused outside the file of the port that carries it** (A077 on `Camera`
   declared in another module). Workaround: tagged aliases (`type Length = f64 @ mm`), which are allowed anywhere.
4. **A package's files share `pub` names only through `use "<file>.bench"`** although `[lines.pub]` reads as if they
   were shared automatically. A doc fix (a Trap is in the package README).
5. **A param slider is linear.** Object distance from 150 mm to infinity (1,000,000) on one linear slider makes close
   focus a few pixels. Workaround: none (type it); a `curve: .log` on `param` would do.
6. **W009 wants `min` and `max` on a number input bound to a ranged target**, though `[gesture.range]` says it takes
   them from the type. Workaround: written by hand in `prescription.bench`.
7. **The kit's `badge` piece is refused in a panel** (G002: a label takes no `tone`). Workaround: a colored bold label.
8. **A choice Control shows its enum's member names** (`microFourThirds`, `fdc`), and the generated radios share no
   `name`, so WebKit shows two checked after a click (shot 4).
9. **In a workbench, a text edit forgets the Controls' picks**: after the typed radius the run re-inits (format back
   to custom, d line) while the form still shows APS-C and F, d, C (shot 4).
10. **A missing builder field is the kit's A064** ("The step `fnumber` of `LensBench` is never called"): the
    language's `check` never runs, so the fix cannot say what a lens needs. Acceptable; listed as the refusal's code.
11. **`wb bundle` without `--package` bundles the entry file alone**, so the page says A005 "No package named
    `lensbench`" (the eWoDnA evidence doc's command has no `--package`; it bundled a single file).
12. **`examples/workbench-page/camera/packages/scene`'s manifest hash is stale** (K006 on `scene.bench`); the copy here
    is rehashed.

> **Correction, leaf `6pMpyq` (agent lenschk65, 2026-12-07).** Gaps 4, 6, 7, 10, 11 and 12 are closed at the source:
> 4 was the spec's wording (`[lines.pub]`, `[pkg.export]` now say "through `use`": explicit imports are the language's rule,
> `[lines.imports]`); 6: a bound input with no `min`/`max` takes the target's range, in the page (`lower::InputRange`)
> and in W009 (`check_bind`); 7: the view package's `badge` set a `tone` a label refuses and now sets the tone's ink as
> its `color`; 10: the A064 tip for a required step never called names the call to add; 11: `wb bundle` finds
> `packages/<name>/` beside the first file or above it (and refuses with where it looked); 12: every manifest under
> `examples/` and `kit/bench/packages/` is held current by `crates/wb-package/tests/it/examples_current.rs`
> (three were stale: the camera's `lensbench` and `scene`, the survey's `site`). Gap 3 did not reproduce: a record in
> another module that a port carries is tagged without A077 (tests pinned in `modules_frames.rs`); what A077 still
> refuses, correctly by `[frame.tag-where]`, is a record only a builder field holds. Left in `examples/lens-bench`:
> `readouts.bench`'s colored label (could now be `badge`) and the tagged aliases in `lens.bench`.

## What Bench made easy

The JS optics ported almost line for line (records, `vec3` arithmetic, an enum for a trace's fate, `fails`-free
optionals for an aimed ray that finds nothing), and the trace agrees with JavaScript to 1e-6 with no special care. The
`check`/`describe` pair gave every refusal a message, a tip and a place for free; the manifest's examples and refusals
became the presets and the Tests row; the hooks and `json_to_val`/`val_to_json` made the readouts testable against the
JS values directly from Rust. The tests over the package passed on their first run (the package was written before
them), so they are claims about the optics, not red/green; the six source fixes above were each red first.

## Handles (leaf Pmnx5W, lenshand65: COMPLETE items 1, 2, 3 and 9)

Grips on the package's cross-section (`section.bench`): per surface a radius handle (not the flat stop's), a
semi-diameter handle on its rim and a gap handle on the axis (not the last surface's); 31 on the double Gauss. They are
`grip(.length(to: p.surface[i].<field>, axis: …, step: …))` with the path passed in as a `Path<f64>` parameter, as the
README's guide says; each drag previews, and its release is one edit of the workbench file's literal (the designs'
surfaces are literals of the workbench file's chain, so none is drawn disabled, H012). Tests: `lens_bench_grips.rs`;
shots `2026-12-07-lenshand65-{1..5}-*.png` (release wasm, `wb bundle` as above, sleepy 1600x1000 / 1600x1300).

**Best focus is a plain function, not an action**, because it writes the page's `Controls.focus`, which the text never
holds (an action's edits are key-path writes into the Program's text, `[action.edits]`). `focus.bench`'s
`bestShift` is the JS reference's closed form (a spot's size is quadratic in the plane's shift, so the least RMS over
the three field points together needs no search): double Gauss d line 0.2199876 mm, F d C 0.1918412 mm, at 1.5 m
-0.0775857 mm, all within 1e-4 of node (the tests hold 1e-4; the port agrees much closer).

Gaps, with the workaround:

13. **A `send` or `play` in a panel does nothing on a workbench's page** (`LiveLayer::click` answers only a tab; "the rest
    of a panel's gestures are the Controls', not made in a workbench's page yet"). A Focus panel with a slider and a
    "Best focus" button would have been the natural place. Workaround: both are Controls in the `ui` block (`focus` a
    `.number`, `bestFocus` a `.buttons()`), drawn by the `.controls` cell; the panel only reads. Lensctl65's area.

    > **Fixed (leaf TzgWv5, panel65):** a part's panel plays into that part's run as the form does (`live_bench/panel_play.rs`,
    > `PartControls::play_in`, which names the Control `<part>.<control>` or the shared Control's page name). A click on a
    > `send` box and a slider's `play` work; a `bind` or `set` target in a panel is still not played on the workbench page,
    > and a Control the file `.hide`s cannot be played by its panel. A page with no `.controls` cell, or only record
    > Controls, gets a player with no form and no keys. The Focus panel now holds the `focus` slider
    > (`play(focus, st.controls.focus)`); tests `crates/wb-core/tests/it/panel_gestures.rs`.
14. **A Control's form does not follow the state**: after the Best focus press the focus slider still shows its last sent
    value (0) while the image plane is at 0.220 (`data-focus-slider` read back in the page). `play(<input>, <state>)`
    is how a view says it, and a panel cannot (13). Workaround: the Focus panel shows the real offset.

    > **Ruled (panel65, VIEWS.md silent):** `[gesture.play]` says a played native control shows `<value>`, "which the view reads
    > from the state", so a panel's slider shows the run's value; `[control.record]` gives a Control only its first value, so
    > the generated form shows the last value played. Both stay. A slider that should follow the state is a `play` in a
    > panel or a view, which is where Lens Bench's now is (the form's `focus` slider still reads the last value played, and
    > the Best focus button leaves it behind; the page file could `.hide` it, which then needs the hidden Control played by
    > its panel, not built).
15. **A `.buttons()` Control's record is "true while held"**, so a "do it once" button is two records (down, up); the step
    reads `[BestFocusHeld max 4]` and acts on `best: true`. A `.triggers` or a `.record` with a click would say it better
    (a `.record` is not drawn by the Controls form).
16. **`f64 in 0...5000 = nan` is refused (A056)**, so `Surface.t` stays unranged and a Grip drags a gap below 0
    (`surfacesCross` then reports it; the text is written all the same). A range with an optional or a sentinel the
    range admits would let the handle stop at 0; `t` could be `f64? in 0...5000`, which changes every reader of `t`.
17. **The harness refuses `sleepy eval`** (any string containing the word, `--file` too), so a synthetic drag cannot be
    run in a live session. Workaround: a user script given to `sleepy open --inject … --inject-world page`, which waits
    for the handles, drags one by the page URL's hash numbers, presses a Control's button and sets a marker the
    `--wait-for js:` reads; then `sleepy shot --session`. Pointer events with `pointerId: 1` and no capture drive the page.
18. **A radius handle moves the radius by the pointer's travel along the axis** (live's port): a 50 px drag of the first
    surface is +18 mm. Right for a 50 mm element, sluggish for -1150 (type it). A handle that drags the curve's own
    sag would be truer to the picture, and needs a Grip kind that maps a point to a radius (a new kind, not tried).
19. **The Controls and the panels both draw "Image plane"** (the Control's label, the panel's row), which reads twice.
    Fine until a panel can play a Control (13).

## Optimizer and export

*2026-12-07, leaf `ENDVUf`, agent lensopt65: COMPLETE.md items 19 and 20, built as three `action` entries of the
`lensbench` package (`exportCsv`, `exportZmx`, `optimize`) plus the `priority` Control. Evidence:
`cargo test -p wb-core --test it lens_bench_actions` (9 tests, `crates/wb-core/tests/it/lens_bench_actions.rs`),
`cargo test -p wb-wasm --test it bench_actions`, and the page built as in the heading above, shots
`2026-12-07-lensopt65-1-open.png` to `-8-zmx.png`.*

| Item | | Evidence |
|---|---|---|
| 19 optimizer with ranked priorities, one undoable edit | **met** | the `priority` menu (six orderings of spot, focal length, compactness) sets weights; the triplet's RMS spot goes 39.1 to 28.6 um with EFL 50.00 to 50.03 mm (`the_optimizer_improves_the_triplets_spot_and_holds_its_focal_length_as_one_edit`: under 0.9 of the start, EFL within 0.2 percent); six radius edits are one `Commit` and one Undo puts the text back exactly (`..._one_undo_takes_its_edit_back`; shot 6: Undo goes dead, Redo live, radii and RMS restored); progress and Cancel between slices (shot 3); compact-first gives a shorter lens than spot-first (57.8 against 59.5 mm image distance on the triplet) |
| 20 CSV and Zemax-style .zmx | **met, the .zmx untried in Zemax** | CSV: a header and a row per surface (`the_double_gauss_exports_as_a_csv_a_spreadsheet_reads`); .zmx: `SURF`, `CURV` (1/radius), `DISZ` (`INFINITY` for the object), `GLAS ___BLANK 1 0 nd vd 0 0 0 0 0 0`, `DIAM`, `STOP`, checked field by field (`..._a_zmx_with_the_formats_fields`; the fields follow quartiq/rayopt's `zemax.py` reader and optiland issue 1282's sample file, no official spec found); shots 7 and 8 show both files as the page saved them |

What was built: `optimize.bench` (the JS reference's pattern search, written as a state machine: one slice tries one
surface a step each way; deterministic, no random numbers, at most 60 passes), `export.bench`, `Readouts.rms` (the d
line's RMS spot at best focus, which the optimizer shrinks; it equals the JS optics' `spotField`, `bestShift`,
`statsAt` to 1e-6 on the triplet: 39.11054894838551 over `pupilGrid(3)`, 38.806495094103155 over `pupilGrid(2)`, which
is what the search's own merit uses). The slices are cheap: a whole triplet run is about 230 slices in 2.5 s of a debug
build.

Gaps, in order of cost:

1. **A workbench file's parts had no actions at all** (fixed at the source, red first). `LiveBench` had no
   `actions`/`action_slice`/`action_commit` and the run worker's session offered only the single Program's, so
   VIEWS.md's `[action.page]` ("each part offers its package's") was a promise. Built: `live_bench/actions.rs` (a part's
   actions, called on the part's state and Program value; edits written into the workbench file's text as one
   `Commit` through the Grip host, a build check by composing the edited text), `live/actions.rs` shares its two
   helpers (`call_on`, `written_text`), `session_run/action_run.rs` runs either (`Target`). Not built: an action whose
   name two parts of different builders share finds the first (`call_on` looks the name up in the whole Program).
2. **The page drew a workbench's Run-pane package half (Actions, Presets, Tests) only on a display frame**, so a
   workbench with `.clock(.none)` showed an empty Run pane until something else drew it (`live_show` called
   `pane_patches` only for a single Program). Fixed at the source, red first
   (`crates/wb-wasm/tests/it/bench_actions.rs`); the presets the heading above lists were probably invisible for the
   same reason.
3. **The brief's premise was wrong: `examples/lens-bench-live/lens.bench` has no `Export CSV` or `Tidy radii`.** They
   are strings in `crates/wb-core/tests/it/live_actions.rs` (`ACTIONS`), spliced into the file for the test.
4. **A click on the Editor tab in `sleepy` left a translucent blue wedge over the Editor bar** that covered the Undo
   button (`click --selector` refuses it as covered; the keyboard's Meta+Z worked). Not investigated: it may be the
   dock's drag overlay never ending for a synthetic click.
5. **A download in a headless WebKit navigates the page to the file** (the link fallback without the artifact's
   `downloads`), so shots 7 and 8 are the files themselves, not a button line. The test checks the line
   (`saved design.csv`).
6. **An action's file is named after the Program's `let` (`design.csv`)**, since `p.name` is that; a workbench that
   wants its own name needs a string the Program carries.
7. **`Edit` values are strings in the kit's `Gives` reader** and parse back to numbers (`written_text`): a radius is
   written to its literal's own spelling (`21.59`), fine for numbers, and the reason a glass cannot be an edit.
8. **No `no change improves` test**: a second run from the first run's result still improves (the steps start at
   3 percent again), so the "at a local optimum" message has no cheap case; the "no focus to hold" message is tested
   on a diverging lens.
## Plots

*Leaf `MUvknd`, agent lensplot65. COMPLETE.md items 12 to 17 as Bench modules over the package: `aberr.bench` (numbers), `plot.bench` (shared drawing), `fanplot`, `spotplot`, `mtfplot`, `aberrplot` (views). Evidence: `cargo test -p wb-core --test it lens_bench` (8 new tests in `crates/wb-core/tests/it/lens_bench_plots.rs`, against `lens_bench_plots_golden.json`, which `node scripts/lens-bench-golden/plots.mjs` prints from the JS reference) and the shots `project/2026-12-07-lensplot65-*.png` (release wasm, `wb bundle` as in the header above, sleepy at 1600x1500).*

Shapes the plots took. A pick (field point, MTF range) is a `step` input kept in `Controls`; every plot's numbers are in `Solved.plots`, filled by `solve`, so the tests read them as JSON with full precision. A plot is drawn on a 640 by 360 canvas in one `plot` frame; its text is pixels and its geometry stretches to the pane.

Gaps found, with the workaround:

1. **A workbench pane's tab shows the view's declared name** (`design.view.crossSection`, 187 px), not its label (`Cross-section`), and the tab strip scrolls when it overflows, its scrollbar drawn over the labels. Five tabs in the 620 px cell lost the last one (shot while building; the "Views" menu button took the click). Workaround: two tab groups (cross-section and prescription; fans, spots, MTF, aberr) and short view names (`fans`, `aberr`). The right fix is the label as the title (a wb-core `page.rs` change, `panes_with`, that moves every pane title test: not made here).
2. **A multi-line condition cannot start a line with `&&`** (E001 "Unexpected `&&`; expected `{`"): the operator ends the line. A trap in the package README.
3. **`[]` as a tuple member or in a `map` result needs a type** (A024, A034): a list of tuples with an empty-list member does not check. Workaround: a record with a typed field (`Key { dash: [f64] = [] }`).
4. **There is no `acos`, `asin` or `log10`** in Bench's math (`[num.math-fns]`). Workaround: `atan2(sqrt(1 - x * x), x)` for the diffraction limit's `acos`, `log(x) / log(10)` for the tick step.
5. **The pane gives a framed view a box the canvas is fitted to, but a frame cannot see the box** (`frame <F>(st, p)` has no size): text stays pixels while geometry scales, so a canvas far from the pane's size crowds its labels (the first, 900 by 440, did at 0.66 of its size). Workaround: a canvas near the usual pane (640 by 360) and a `Trap`. A `v.size` in `View`, or a frame that said "size to the box", would remove the guess; a circle in a framed view is also stretched with the pane (the Airy disk is a polyline, so it stretches the same way as the spots).
6. **A rotated label keeps its `transform`** on a lifted (`at`) text, though `[land.at]` says a lifted element keeps nothing of its own: the y-axis titles rotate (shots). Worth a line in VIEWS.md.
7. **`wb bundle`'s page needs several seconds after `sleepy open`** before the run is checked ("checking..."); `--wait-for 'js:...'` cannot read `document.body` in sleepy's isolated world, so the shots sleep 8 s.
8. **The fixture's `play` assumed `step` has exactly two picks** (`port(4)` for the focus request); it now takes each input by name (`play_picks`), so other agents' new `step` inputs need no edit there.

Not measured: the cost of a solve. Plots add about 900 aimed rays per solve (3 fields of 61 rays per wavelength, two fans of 41 per wavelength, 21 per wavelength for spherical aberration, 44 for field curvature) to the 160 the section and vignetting already trace, and `solve` does them whether or not a plot is shown (a dragged Grip re-solves each move). If a drag lags, move the plots to a lazier path (compute in the view of the pane that shows) or cut `FAN_POINTS`/`SPOT_RINGS`.

Green on first run: the eight plot tests passed once the module compiled (the math was written before them), so the numbers' tests are claims about the port, not red/green; the render test (every plot placed and its axes titled in unit-labeled text) was red first (no views).
