# `wb run`: a workbench executed headless, driven by commands on stdin

Design for leaf `ELrs0n` under `QhbqGq` (run71, 2026-12-08). It settles the command grammar, how elements are addressed, the output, how time advances, how it relates to `wb play` and run logs, the exit codes, where the code lives and what a script looks like; then the build leaves. Nothing here is built.

**Ben's brief (2026-12-08), restated.** `wb run <file>` opens a Program or workbench in wb-core natively, as the page would, with no browser. Views print as text, the timeline runs on its clock, and commands on stdin, one per line, act on it and print what changed. **One command set** serves headless mode, the live-page bridge (`JeBOAg`), the in-page agent's verbs and the book's `wb:` links (whose verb names it adopts: [the book design](2026-12-08-book-design.md), section 3 and its correction). `--layouts` reports per-size layout findings, which are information and never a failing exit, unless the author declared the box must fit, and then a warning. An edit of a Program literal at T must be a command (arm A, item 6: three epidemic legs could not test a slider-only workbench, [findings](2026-12-08-guide-trial-arm-a-findings.md)). It must cover `V4YhK9` (print exactly the page's Diagnostics rows) and `jKEgqR` (gestures routed through wb-core's own `Live`, shots at T, audio peak and RMS with a silence warning).

**Who waits on it.** `V4YhK9` and `jKEgqR` become commands of `wb run` (their criteria move to its leaves, below). `JeBOAg` sends the same lines to a real page. The book's `wb check --book-run` (`AdtNby`) runs each page's links on a fresh headless session. `scripts/guide-trial/check.sh` step 3 stops needing `sleepy` for diagnostics.

## What exists to build on

- **The page is two cores and a relay.** The editor core (`wb_core::Session::with_remote_runs()`) holds the texts, the history and the Diagnostics slots. It never runs a program: at a settle it sends `Request::Run` with a `RunJob`. The run worker (`wb_core::session_run::SessionRun`) takes the job, opens a run with its live views (`Live` for a single Program, `LiveBench` for a workbench file) and answers a `RunReport` and requests (`Slots`, `Step`, `Log`, `Mark`, `Open`, the commits from releases and actions). `web/relay.js` and `web/boot.js` route these between the two; every branch there is about where bytes go. **No native code wires the two cores together today**: the tests drive one or the other (`tests/it/remote.rs`, `session_bench.rs`).
- **Views are DOM patches.** `Live::show`, `event(&Event)`, `resize(w, h)`, `tick()`, `SessionRun::frame(wall_ms)`, `seek(t)`, `pause`, `resume`, `step_once`, `pull_audio(blocks)`. An `Event` names a node id, a kind (`schema::event`), a point in the marked box and the box size. The rendered tree behind the patches is wb-ui's `DomNode` (with `key`, `gestures`, `listens`, `text`), held inside `Live`; patches alone do not carry keys or gestures. `examples/play_controls.rs` and `tests/it/form_pane.rs` each rebuild a small tree from patches by hand.
- **The page's findings.** `Session::diagnostics()` gives the slots `host`, `tests`, `load`, `halted`, `run`; each row already has one printed form, `Entry::console_line` (`<file> <line>:<col> <code> <severity>: <message>`), the line the page prints to the browser console. A panel's problem at its real pane size is `WB007`, severity note (`live/panel_findings.rs`).
- **The run log.** wb-run's `RunLog` holds `event`, `value`, `param`, `rebuild` (the whole entry text) and `frame` inputs; `RunRecord` and `WorkbenchRecord` are its records, and `replay` checks one. `wb bench play` and `wb play` play a log and print per-instant hashes; `--input <row>` (DyX5m2, a week old) adds one raw input row without a file. A raw input bypasses the views and the form, which is why `jKEgqR` says a pad wired to the wrong index passes everything.
- **The book's verbs.** `wb_book::link::VERBS`: `open`, `set`, `control`, `show`, `reveal`, `book`, `edit`, `action`, `seek`, `pause`, `resume`, `play`, `ask`, each with required, one-of and optional argument names, written `wb:<verb>?<arg>=<value>&...`.
- **The agent.** wb-agent's tool takes a Bench snippet or a bare command line (`command_to_snippet`); its verbs (`source`, `report`, `check`, `show`, `build`, `at`, `play`, `apply`, `edit`, `editAll`, `fix`) run `wb` commands on the agent's own world (`wb_core::session::agent_world`), not on what the person sees. `play(until, inputs)` passes raw `--input` rows.
- **Layout.** wb-panel's `inspect` and `report` (the monospace bound, `Monospace`); a box sized `.fit`, `.px(n)` or `.fill` (VIEWS.md `[panel.sizes]`); the dock's model (`chrome::dock_model`, shares per split) and its narrow mode at `NARROW_PX` (900); a framed view's landing (wb-ui `land.rs`).
- **Crate order matters.** `wb-core` depends on `wb-commands` and `wb-book`, so neither can call `wb-core`. `wb-cli` depends on `wb-commands` alone today.

## Decisions

### 1. The grammar: three options

**G1: the URL form on every line** (`wb:control?name=gain&value=0.5`). One spelling everywhere, and a book link is a script line as-is. But percent-encoding is miserable to type and read (`find=let%20f%20%3D%202`), and a line is long.

**G2: words, `<verb> <arg>=<value> ...`, mechanically equal to the URL.** `control name=gain value=0.5` is `wb:control?name=gain&value=0.5`: the verb, then the same argument names, in any order. A value with a space or `=` is double-quoted (`find="let f = 2"`, with `\"` and `\\`). A line beginning `wb:` is read as the URL form, so a book author pastes a link into `wb run` to see what it does. Each command prints back in its canonical word form, and the two forms round-trip.

**G3: Bench calls, as the agent's tool takes** (`press(el: "pads/kick")`). Typed and checked by bench-check. But a shell script of Bench calls needs the checker to parse each line; an argument's type has to be a Bench type (a point, a key path); and the book and the bridge would need a second, textual form anyway.

**Recommend G2.** It keeps the book's table as the single source of names and arguments; it is what a model types without thinking (it already accepts the agent's bare command lines); and it needs no encoding. G1 stays readable on every line, because a `wb:` line is accepted. G3 stays the agent's: wb-agent's shorthand already maps a bare command line to a snippet, and a new verb `run(lines)` (leaf "the agent's run verb") hands lines to the same parser. **Positional arguments are left out** (`press kick`): every argument is named, as in the URL, so the two forms stay one. The paper dogfood (below) is where a positional shorthand would earn its place.

A line is:
- blank, or `#` and a comment: skipped;
- `[@<T>] <verb> [<arg>=<value>]...`, where `@<T>` (seconds, decimal or `n/d`) first runs the clock to T (refused if T is in the past), then does the command;
- or `[@<T>] wb:<verb>?...`.

A fence reference (`value=#<id>`) is a book's own; on a line it is refused with the reason.

### 2. The one table

The command table moves out of `wb-book` into a new leaf crate, **`wb-verbs`** (depends on `wb-base` only, builds for wasm): the verbs, their argument specs, the `Command` type, the line parser and printer, and the URL parser and printer (`classify` and `decode` move with it). `wb-book` imports it; `wb_book::link` keeps the book's own rules (the scheme treatment, fences). Each verb carries **which surfaces may send it**: a link may not `shot`, `expect` or `record`; headless cannot `ask` (no model) and answers `ask` with "not run headless", a note. Passed over: keeping the table in `wb-book` (a book crate would own the runner's vocabulary) and putting it in the headless crate (`wb-book` sits below `wb-core` and could not import it).

The verbs (a draft for the dogfood to test; names marked *book* are `VERBS`' own and keep their arguments):

| Verb | Arguments | Does |
|---|---|---|
| `open` *book* | `name` | a `pub let` or a package example, as the picker or Presets do |
| `set` *book* | `value` and one of `param`, `path` | writes a param's literal (a slider release) or a builder literal by key path (a Control with `to:`, a Grip): **the edit of a Program literal at T** |
| `control` *book* | `name`; one of `value`, `press`, `index`+`hold` | plays a Control through the generated form, as a person would |
| `action` *book* | `name` | runs an action, as its Run-pane button does |
| `show` *book* | `pane` | brings a pane to front |
| `reveal` *book* | `file`; one of `name`, `find` | selects in the Editor; prints the selected lines |
| `edit` *book* | `file`, `find`, `with` | one undoable text edit; it settles at once (section 4) |
| `seek` *book*, `pause` *book*, `resume` *book* | `t` | the Timeline pane's moves |
| `play` *book* | `log` | plays a run log from its start |
| `ask` *book* | `q` | headless: a note, not run |
| `book` *book* | `page`, `at` | headless: prints the page's heading and its links |
| `wait` | `for` | runs the clock forward `for` seconds, as the page running unpaused would |
| `press` | an element (section 3) | pointer down and up at one instant: a tap |
| `hold` | an element; `for` | pointer down; with `for`, up after that many seconds of clock |
| `release` | an element, or none (every held one) | pointer up |
| `drag` | an element; `to`, or `path` (`x,y;x,y;...`); `steps` | a Grip or `drag` gesture along the points, in the view's frame units |
| `key` | `code` (a `KeyboardEvent.code`); `for` | key down, and up after `for` (or at once) through the core's key table |
| `print` | `pane` (default: every pane) | each pane as text: a part's `text` hook, a view's outline (wb preview's view rows), a panel's boxes (wb-panel's report) |
| `diagnostics` | none | exactly the page's Diagnostics rows, in `console_line` form (`V4YhK9`) |
| `layouts` | `size` (repeatable as `size=WxH,WxH`) | section 6 |
| `audio` | none | peak and RMS since the last `audio` (or the start), and silence as a warning (`jKEgqR`) |
| `shot` | `file`; `pane` | writes the panes at T (section 7) |
| `expect` | one of `out`, `text`, `diag`, `audio`; `value` or `has` | an assertion: its failure fails the command (section 5) |
| `names` | none | everything addressable, as ready lines: panes, Controls with kind and range, params, Programs and presets, actions, and every view element that takes a gesture with its key path and label |
| `record` | `file` | writes the session's run record (wb-run's `RunRecord` or `WorkbenchRecord`, the one format) |

`names` is printed once at open: a small model copies a line, as `wb show`'s `link` rows serve book authors.

### 3. Addressing a view element

An element of a view is named in one of three ways, and each resolves on the view's rendered `DomNode` tree (a query `Live` and `LiveBench` gain), never on the patches:

- **By key path**, `el=<view>/<key>/<key>`: the view's pane name (as `show` names it; `<part>.<view>` in a workbench file), then the keys from the root down, skipping unkeyed nodes. Keys are unique among siblings (`[node.key]`, G008), so a path names one element.
- **By label**, `label="<text>"` (with `view=<view>` when two views share it): the element whose own text, `title` or `aria-label` equals the text. Two matches is an error that lists both by key path.
- **By place**, `view=<view> at=<x>,<y>`: a point in the view's frame units for a framed view (the units the author wrote), else CSS pixels from the box's top left.

A Control of the form is named by its Control name (`control name=...`), a part's `<part>.<control>` in a workbench file, as the book does. A gesture is then built as the page builds it (the node id, the event kind, the point in the marked box, the box size) and sent through `Live::event` or `SessionRun::bench_event`: **the core's own routing, never a raw input**. That is what makes a pad wired to the wrong index fail: the script presses the pad the person sees, and an `expect` checks the effect.

### 4. Time: three options

**T1: a virtual clock that moves only on command.** `wait for=`, `@<T>`, `seek`, and the gestures with `for=` move it; nothing else does. At each nominal display frame (1/60 s) the host calls `SessionRun::frame` with the virtual time; an audio Program's blocks are pulled at its rate as the clock passes. Deterministic: the same script on the same files gives the same output and the same record.

**T2: the real clock.** Commands act when they arrive, the run plays at wall speed, as a page would for a person watching. Honest about pacing, but two runs differ, a script's timing depends on the machine (the M1 Air against the M5 Pro), and nothing a check prints can be compared.

**T3: every line stamped**, as a run log is (`@0.5 press ...` required on each line). Deterministic, and a script reads like a log; but a human typing interactively must compute stamps, and "wait a bit, then look" becomes arithmetic.

**Recommend T1, with T3's `@<T>` as an optional prefix.** Deterministic by default; a script can be written either relative (`wait for=0.5`) or absolute (`@1.5 ...`). A demand-clock Program moves only on its inputs, as in the page. **An edit settles at once**: the page's 250 ms debounce is the person's typing pause, and in a script the run's T does not move while it passes (the page would keep playing for that quarter second; named in `wb run --help`). Pause and resume act as the Timeline pane's do: while paused, `wait` moves the display frames but not the run. T2 is parked (`--realtime`, for a human watching a sound play), until someone asks.

### 5. Output, success and exit codes

**One text form, no `--json` for now.** Each command prints a block: the command echoed in its canonical form after `> `, then one row per change, then `ok`, `note: <why>` (a command not run headless) or `error <code>: <message>` with a `tip:`. Every row starts with its kind, so a script greps it:

```bench-shape
> <the command, canonical>
@ <T>
  edit <file>:<line>  <old line>  ->  <new line>
  text <part>  <a text hook line that changed>
  out <name> = <json>
  view <pane>  <n> nodes changed: <key path> <what>
  diag + <console line>
  diag - <console line>
  audio peak <dB> rms <dB>
ok
```

Passed over: a second, JSON form (every other `wb` verb has `--json`, but the bridge carries the same lines, and a form nobody reads drifts); add it when a reader asks.

**What fails a command:** an argument that does not parse or does not resolve (an unknown element, with did-you-mean), a refusal by the core (a Control refused in this state), a trap in a hook, a failing `expect`, and `diagnostics` showing an error-severity row (`V4YhK9`'s exit 1). **What never does:** a note, a warning, a layout finding (Ben's ruling, 2026-12-08), a silent audio run (a warning: `audio` and `expect audio=...` are how a script makes silence fail).

> **Correction (2026-12-08, session 75): what `wb run` reads and hits is what a person sees** (leaves `Da2HBw`, `DqUeI7`). (1) `print pane=` and `expect pane=` of a panel read the shown tab's content and every tab's label (`tab "<label>"` lines, the shown one marked `(shown)`), not every tab's content: the page draws a tabs box's first tab; `tab=<label>` reads another, and a label no tab has is refused with the labels there are. (2) Hit testing follows paint order: of the gesture elements whose bounds hold a point, the last drawn wins (not the smallest); bounds apply every `transform` above an element (`translate`, `scale`, quarter-turn `rotate`, axis-aligned `matrix`), and any other transform makes the element it holds unreachable, named in the refusal, rather than hit in the wrong place. The check-time half of that ruling (refusing such a transform in `wb check`) is the render check's, in wb-ui: built (leaf `aVUYfo`) as W015, a warning, for a `rotate` that is not a multiple of 90 degrees on, above or inside a gesture element (wb-ui has no skew: its `Transform` is translate, rotate and scale); headless still refuses it when the element is addressed and `names` prints it as a comment. Also built (`aVUYfo`): a `hits: .all` layer's shapes that take no gesture stop the pointer, and `at=` on a stacked pane is a point of the bottom layer's frame, converted to each layer's own. An element fully covered by another is refused, naming the one on top (`names` prints it as a comment); a path shared by stacked layers is the upper layer's.
>
> **Corrected (session 73):** the stop at the first failure below was overturned by the house batch rule (Taste call 2's correction, below): a script runs every line, a failed act cascades the lines after it, and a summary line ends the run. Built that way; `wb run --help` is the authority.

**Script and interactive.** When stdin is not a terminal (a script), the first failed command stops the run: it prints `stopped at line <n>: <k> lines not run` and exits 1. At a terminal, a failed command prints its error and the next line is read. Same commands, same output; only the stop differs.

**Exit codes**, the house table: 0 every command ran clean (notes and warnings allowed); 1 a command failed (above), or the file does not check or build (its findings print first, as `wb bench check` does); 2 usage (a bad flag; in a script, a line that does not parse, named by number); 3 a budget ran out; 4 a file unreadable; 5 the environment.

### 6. `--layouts`

`wb run <file> --layouts [--size <w>x<h>]...` (and the `layouts` command at T) lays the page out at each size: by default 390x844 (a phone), 720x900 (a Claude artifact pane) and 1440x900 (a desktop). Per size it prints:
- the dock: narrow (tabs, below `NARROW_PX`) or its splits, and each pane's size in pixels;
- each panel at its pane's size: the boxes that overflow, wrap, clip, are squeezed or overlap another, with wb-panel's tried fix (the solver the page uses);
- each framed view: elements whose landed geometry falls outside the view's box (clipped);
- each view drawn as HTML flow: `unmeasured` (the browser's CSS lays it out; the bridge, `JeBOAg`, measures it).

Text widths use the monospace upper bound, said once in the header: fits here, fits in the page; a near miss here may fit there. **Findings are notes.** A finding is a **warning** only where the author declared the box must fit: a box sized `.fit` that overflows, or a `.px(n)` box the cell squeezes. The page's `WB007` follows the same rule (today it is always a note, which is right for the rest). Neither ever fails the exit.

Pane sizes need the chrome's own sizes (the bar, a tab strip), which today live only in `web/host.css`. They become constants in wb-core (`chrome` metrics), and a test holds `host.css` to them, as `panel_style()` is already held.

### 7. Shots

`shot file=<f> [pane=<p>]` writes what the panes show at T, on the run's state (not a preview sample: `jKEgqR`'s gap (a)). A panel writes a PNG (wb-panel's `picture`, already pixel-equal to the JS one); a view writes its SVG markup to `<f>-<pane>.svg` (a vector file a person or model opens); a part with only a `text` hook writes its text. **A PNG of an SVG view needs a rasterizer, which is a dependency**: parked, and Ben's call (below). A GPU surface is drawn as its CPU reference pixels at the view's size (the interpreter's, as `wb gpu` does), or listed as not drawn when that is too slow; the leaf measures and decides.

### 8. Where the code lives

- **`wb-verbs`** (new, leaf crate): the table, `Command`, both parsers and printers. Pure.
- **`wb_core::headless`** (new module folder in `wb-core`): the headless page. It holds both cores in one process and routes their requests as `relay.js` does (`Run` to the run worker, its report and `Slots`, `Step`, `Log`, `Mark`, `Open` and commits back to the editor core; `Timer` and `Frames` on the virtual clock; `Measure` answered by the monospace bound; `StorageGet` answered empty; GPU requests set aside with a note; audio pulled on the clock). It keeps a mirror of each host node's patches, executes `Command`s and prints the rows. It lives in `wb-core`, not a crate above it, because the agent's world is in `wb-core` too and its `run(lines)` verb needs the same host. Its decisions stay in Rust; it adds no JavaScript.
- **`wb-cli`**: `wb run`'s thin part (flags, opening the files, the stdin loop, the terminal test, the exit code). `wb-cli` gains a `wb-core` dependency; `wb-commands` cannot call `wb-core` (the crate order), so `wb run` is dispatched in `wb-cli` before `run_cli`, and `wb help run` still answers from `wb-commands`' help pages. The files are gathered by the function `wb bundle` already uses, exposed from `wb-commands`, so `wb run` opens exactly what a bundled page carries.
- **The bridge (`JeBOAg`)** sends the same lines over its transport; the page side parses with `wb-verbs` and executes on the live session. Its design is that leaf's.

### 9. What it folds and retires

- **`--input <row>` on `wb play` and `wb bench play` retires** once the agent's `play` moves to `run(lines)`: a raw input row is what `jKEgqR` says tests nothing, and `control`, `set` and the gestures cover each use through the form. Its one week of use is the agent's `play(until, inputs)` and the guide's testing page.
- **`examples/play_controls.rs` retires** into `control` (its output, the commit a Control makes, is `control`'s `edit` row); `scripts/control-to-dogfood` moves to `wb run`.
- **`wb play` and `wb bench play` stay**, as the verbs of a log and a record: per-instant hashes and `--replay` are how determinism is checked, and a log is a run's outside inputs, below the views. `wb run`'s `record` writes the same record format and `play log=` plays a log, so there is no second format. Whether they later fold into `wb run --log` is a question for after the dogfood (a backlog item when this is ruled).
- **`wb preview` stays**: it lays a view out on samples with no run, which `wb run` does not replace.
- **`wb check --book-run` becomes `wb run <file> --book`**: `wb check` lives in `wb-commands`, which cannot reach `wb-core`'s headless page. Each book page runs on a fresh session, its links in order, and a link that is refused or traps fails the run. (The book design named `wb check --book-run`; the crate order is why it moves. Main thread: say so in `AdtNby`.)

### 10. A script, as `check.sh` would use it

```bench-shape
# <workbench>.wbrun: does <the task> work?
names
control name=<control> value=<value>
wait for=1
expect out=<output> value=<json>
press el=<view>/<key>
expect text=<part> has="<words the text hook should show>"
set path=<program>.<key path> value=<literal>
wait for=1
print pane=<view>
diagnostics
```

`wb run <workbench>.bench < <workbench>.wbrun` prints the blocks and exits 0, or stops at the first failed line and exits 1. *(Corrected, session 73: it runs every line by the batch rule and exits 1 if any failed; see section 5's correction.)* `check.sh` step 3 becomes `wb run <entry> --diagnostics --layouts < /dev/null` (no error row; layout rows are information), and `sleepy` is kept only for console errors and the screenshot. The guide's "done when" asks for one script with a gesture, an `expect` and `diagnostics`.

## The workbenches it must serve

The founding ones are DMG, fields and data. **It must serve the FM synth** (`examples/fm-synth`): a keyboard of `key` and `on: hold` Controls, an audio clock, no Grips; it is the test of `key`, `hold`, `audio` and the silence warning, and of time on an audio clock. **And Lens Bench** (`examples/lens-bench`): Grips (`drag` in frame units), `to:` sliders (`set path=`), panels (`--layouts`), a book with a Quick Start (`--book`), a workbench file's `<part>.<name>` names. The epidemic task of arm A (slider-only) is the test of `set path=`. The PEG playground is the non-game leg's second choice (actions and text edits).

## Dogfood before the grammar freezes

Per AGENTS.md ("Dogfood our own designs"), and run by the main thread (subagents dispatch no agents):

1. **A paper leg, before leaf "The one command table" lands.** Three blind legs (two Sonnet, one Haiku; no Opus), each given what earlier trial arms got (START.md, API.md, the task, the rules, a check script) plus a draft `wb run --help` page written from sections 1 to 5 and 10. Tasks: (a) a script that proves pressing a key of the FM synth's keyboard view plays a note and that releasing it ends the sound; (b) a script that drags a Grip of Lens Bench's section view and checks the value the panel shows; (c) a script for the arm A epidemic workbench that changes the infection rate and checks the peak moved. Each writes its scripts and a report: what it guessed, where the help misled it. Read as design research ([dogfooding.md](dogfooding.md)): positional arguments, the element forms and `expect`'s shape are the likely pressure points. Changes go into this doc as a marked correction before the grammar leaf starts.
2. **A live leg, as the stage's close**: the same three tasks with the built `wb run`, scored by whether the scripts run and catch a planted defect (a pad wired to the wrong index; a silent synth; a slider whose `to:` writes the wrong field).

## Ben's rulings (2026-12-08, session 71)

> 1. **Grammar: G2**, as recommended.
> 2. **A failed command exits 1, and a script follows the house batch rule** ([cli-design.md](agents/cli-design.md) ▸ Batches: "apply what can be applied"), which overturns section 5's stop at the first failure. Ben pointed at the house CLI rules; the main thread's reading: a failed assertion (`expect`, `diagnostics` with an error row) changes no state, so the next lines run; a failed act (a gesture, `control`, `set`, a line that does not parse) leaves the run in a state the script did not mean, so every later line that acts or asserts is reported as *cascaded*, not run. One status line per command either way, a summary line at the end (`<n> ok, <n> failed, <n> cascaded`), exit 1 if any failed. Interactive mode is unchanged.
> 3. **Text plus `--json`** from the start ([cli-design.md](agents/cli-design.md): "a stable machine shape is always one `--json` away"), which overturns section 5's one text form. The JSON is one object per command (the canonical command, its rows by kind, its status), from the same typed result the text prints.
> 4. **`.fit` and `.px(n)` suffice** to say "must fit"; no minimum word.
> 5. Calls 3 (`expect` in the shared set), 5 (an `.svg` shot) and 6 (`wb play` and `wb bench play` stay while `--input` retires) were not put to Ben; the main thread takes the recommendations, and Ben can overturn them.

> **Correction (2026-12-08, session 71): the paper dogfood** ([findings](2026-12-08-wb-run-paper-dogfood-findings.md)). No grammar change. Added to sections 2 and 3:
> - `expect` subjects: `out=`, `text=` (a part's hook), `pane=` (what `print` shows for a view or panel), `path=` (a literal read back from the source), `audio=`, `diag=`; comparators `value=` (with `within=`), `above=`, `below=`, `has=`, `lacks=`, and `changed=yes|no` against the subject at its previous `expect` or `print`. A failed `expect` exits 1.
> - `audio` also reports the strongest partial in Hz and the nearest note; `expect audio=pitch value=<Hz> within=<cents>`. `expect audio=` reads the window since the last `audio` or audio `expect`.
> - `names` lists every element that takes a gesture, keyed or not: an unkeyed one gets a positional segment (`el=<view>/2/1`), and each row gives the element's landed point and label. A Grip is also addressed by the literal it edits, `grip=<key.path>`. `drag` takes `by=<dx>,<dy>` beside `to=` and `path=`, and ends with the pointer up (a Grip commits then).
> - The help shows a sample `names` block for a Program and for a workbench, says a Program's part is its open `pub let`, and says `control` plays a Control through the form while `set` writes a literal by name or path; the wrong one is an error whose tip names the other. `hold` without `for=` stays down until `release`. The first `pub let` opens.

> **Correction (2026-12-08, leaf `Fl5SWS`, the book's verbs): what building them found.** (1) **`open` of a `pub let` has no picker to click.** Section 2's table says `open` is "a `pub let` or a package example, as the picker does", but the page runs the first Program of the file that has views and its function picker lists the file's no-argument `fn`s, not its `pub let`s (`live.rs` `derive`; `model.rs` `functions`). So `open name=<pub let>` succeeds only for the Program already open, and says why for another; a package example opens (its Preset's button). Opening another `pub let` needs a product change (a chosen Program in the run job), which is a design choice for Ben. **Closed 2026-12-08 (leaf `Z6tc9c`):** the run job names a chosen Program (`RunJob::program`), the report lists the Programs the page can open (`RunReport::programs`), the Run pane has a "Program to open" picker when a file holds more than one, and `open name=<pub let>` switches the run on the headless page and in the page alike (`Session::open_program`). (2) **`control index= hold=` takes seconds** (the resolver's rule, `index=60&hold=1`), where `control_rule`'s tip says `hold=<yes|no>`; a tap with `press=` holds one display frame. (3) **A `set path=` edit is a commit**, so a record that holds one carries a rebuild input, which `wb play --replay` refused (N011) until `replay_workbench_source` was used for such records; it is now. (4) **`wb run` writes `record file=`** (the executable writes a block's `File` rows; it did not). (5) A vector Control is played `control name=<n> value=<x>,<y>`, an empty component left as the form shows it.

## Taste calls for Ben

1. **The line grammar: G2** (`<verb> <arg>=<value>`, every argument named, the URL form accepted), over the URL form everywhere (G1) or Bench calls (G3).
2. **A script stops at its first failed command** (exit 1, the rest named as not run), over running every line and counting failures.
3. **`expect` is in the shared vocabulary** (headless and the bridge; never a link): without it a check can only print, and `jKEgqR`'s "fails a wb play" needs an exit code.
4. **One text output, no `--json`** for now, against every other `wb` verb having one.
5. **A shot of an SVG view is an `.svg` file**, not a PNG: a PNG needs a rasterizer crate (a dependency, so your call); panels already write PNG.
6. **`wb play` and `wb bench play` stay as the log and record verbs**, `--input` retires; folding them into `wb run --log` waits for the dogfood.
7. **No declared minimum exists for a panel box today**: only `.fit` and `.px(n)` can say "must fit". Is that enough for the warning rule, or do you want a word for a minimum (a language change)?

## Decisions made here (the agent's, for Ben to check)

- The table moves to a new leaf crate `wb-verbs`; the headless page is a module of `wb-core`, not a crate (section 8).
- `wb check --book-run` is spelled `wb run --book` because of the crate order (section 9).
- An edit settles at once on the virtual clock (section 4).
- `names` prints once at open.
- Default layout sizes 390x844, 720x900, 1440x900; heights are my choice, the widths Ben's.

## Build leaves

> To be imported under `QhbqGq` by the main thread (dry run clean, 2026-12-08); once imported, the tracker is the plan (`job edit`, not this YAML).

File ownership, so leaves fan out: "The one command table" owns `crates/wb-verbs/` and `crates/wb-book/src/link.rs`. "The headless page" creates `crates/wb-core/src/headless/` with `mod.rs`, `host.rs`, `clock.rs`, `mirror.rs`, `exec.rs`, `print.rs`. Each later leaf adds its own file there (`book_verbs.rs`, `gestures.rs`, `audio.rs`, `shot.rs`, `layouts.rs`) and one arm each in `exec.rs`'s dispatch, a small shared edit (the conflicts are one-line; fan out anyway). The CLI leaf owns `crates/wb-cli/src/run.rs` and its tests.

```yaml
tasks:
  - title: "Ben rules wb run's taste calls"
    ref: rule
    labels: [decision]
    desc: |
      Why: seven choices in project/2026-12-08-wb-run-design.md ("Taste calls for Ben") shape every build leaf of wb run; the grammar ones must be settled before the paper dogfood, or the legs test a design nobody chose.

      What: Ben's answer to each of the seven, recorded in the design doc as a dated "Ben's rulings" section (and any change to sections 1 to 10 as a marked correction). The calls: the line grammar (G2 recommended); a script stops at its first failure; expect in the shared vocabulary; one text output, no --json; a shot of an SVG view is an .svg file (a PNG needs a rasterizer dependency); wb play and wb bench play stay as log verbs while --input retires; whether .fit and .px(n) are enough to say "must fit" or a minimum word is wanted.

      Out of scope: the paper dogfood (its own leaf).
    criteria:
      - "The design doc has a dated rulings section answering all seven calls"

  - title: "Paper dogfood of wb run's grammar: three blind legs write scripts from the draft help"
    ref: paper
    blockedBy: [rule]
    desc: |
      Why: AGENTS.md "Dogfood our own designs": fresh agents use the draft before the grammar freezes. The main thread runs it (subagents dispatch no agents).

      What: three blind legs (two Sonnet, one Haiku; never Opus), each given START.md, API.md, the task, the rules and a check script, as earlier trial arms were (project/dogfooding.md), plus a draft `wb run --help` written from sections 1 to 5 and 10 of project/2026-12-08-wb-run-design.md. Tasks: (a) the FM synth (examples/fm-synth): prove pressing a key of its keyboard view plays a note and releasing it ends the sound; (b) Lens Bench (examples/lens-bench): drag a Grip of the section view and check the value the panel shows; (c) the arm A epidemic workbench (slider-only, project/2026-12-08-guide-trial-arm-a-findings.md item 6): change the infection rate and check the peak moved. Each writes its scripts and a report of what it guessed and where the help misled it.

      Read the legs as design research, not as specs: positional arguments, the three element forms (key path, label, place) and expect's shape are the likely pressure points. Diverge on what would remove each friction, then converge.

      Out of scope: building anything.
    criteria:
      - "A dated findings doc in project/ reports the three legs' scripts and friction, with metrics (tokens in/out, wall)"
      - "The design doc carries a marked correction for each grammar change the legs led to, or says none was needed"

  - title: "The one command table: a wb-verbs crate shared by the book, wb run, the bridge and the agent"
    ref: verbs
    blockedBy: [paper]
    desc: |
      Why: Ben (2026-12-08) wants one command set across headless wb run, the live-page bridge (JeBOAg), the in-page agent and the book's wb: links. Today the table is wb_book::link::VERBS, and wb-book sits below wb-core, so the headless page cannot own it and the book cannot import it from there.

      What: a new leaf crate, crates/wb-verbs (depends on wb-base only; builds for wasm32-unknown-unknown), holding the verb table (the book's thirteen verbs with their argument names unchanged, plus the run verbs of the design's section 2 as ruled), each verb's surfaces (link, headless, bridge, agent: a link may not shot, expect or record), a typed Command, the line parser and printer (section 1: `[@<T>] <verb> <arg>=<value>...`, double-quoted values with \" and \\, `#` comments, a `wb:` line read as the URL form) and the URL parser and printer, moved from crates/wb-book/src/link.rs (classify, decode). wb-book imports it and keeps the book's own rules (scheme treatment, fence references). The two forms round-trip: every command printed as a line parses back to itself, and as a URL too.

      Already decided: G2 grammar, every argument named, unless the rulings section of project/2026-12-08-wb-run-design.md says otherwise; read it and the paper dogfood's correction first. Argument values stay text here; the executor resolves them against the workbench.

      Seams: crates/wb-book (the resolver and wb show's link rows must not change behavior; their tests stay green), crates/wb-commands/src/book_check.rs, Cargo.toml's workspace members. Owns crates/wb-verbs/ and crates/wb-book/src/link.rs.

      Out of scope: executing anything (the headless page's leaf); the bridge's transport.
    criteria:
      - "cargo test -p wb-verbs covers each verb's argument rules, the quoting, the @T prefix and comments, and a round-trip test over every verb in both forms"
      - "cargo test -p wb-book passes unchanged with link.rs reading the table from wb-verbs"
      - "wb-verbs builds for wasm32-unknown-unknown in the hook's wasm build"

  - title: "The headless page: both cores in one process on a virtual clock, with print and diagnostics"
    ref: host
    blockedBy: [verbs]
    desc: |
      Why: wb run opens a workbench "as the page would". The page is two cores (the editor core, Session::with_remote_runs, and the run worker, SessionRun) joined by web/relay.js and web/boot.js; no native code joins them today. This leaf is the base every other wb run leaf builds on, and V4YhK9 (print exactly the page's Diagnostics rows) is met here.

      What: a module folder crates/wb-core/src/headless/ with a Page that opens a texts::Open (as the page's load_texts does), routes every Request as relay.js does (Run to the run worker; its report through apply_report; Slots, Step, Log, Mark, Open and commits to the editor core; Timer and Frames on the virtual clock; Measure answered by the monospace bound; StorageGet answered empty; GPU requests set aside with one note), keeps a mirror of each host node's patches, and executes wb-verbs Commands. Built here: the virtual clock (design section 4: it moves only on wait, @T, seek and a gesture's for=; nominal display frames at 1/60 s through SessionRun::frame; pause and resume as the Timeline pane's; an edit settles at once), and the commands wait, seek, pause, resume, print (a part's text hook, a view's outline in wb preview's view-row form, a panel's report), diagnostics (Session::diagnostics() rows as Entry::console_line, a failure when one is an error), names (everything addressable as ready lines) and record (wb-run's RunRecord or WorkbenchRecord). Output rows and the ok, note and error endings follow section 5; a Live or LiveBench query that gives a view's rendered DomNode tree is added for print and the later gesture leaf.

      Seams: crates/wb-core (session.rs, session_run.rs, live.rs, live_bench.rs: queries only, no behavior change), web/relay.js as the reference for routing (read it; change nothing in web/). Creates headless/{mod,host,clock,mirror,exec,print}.rs; later leaves add a file each and an arm in exec.rs.

      Out of scope: the CLI (its own leaf), gestures, the book verbs, audio, shots, layouts.

      Risks: a request kind relay.js handles that this misses shows as a run that never settles; test each kind. The run worker's More (live_continue) must be drained on the clock.
    criteria:
      - "Tests open Lens Bench and the FM synth headless, wait 1 s, and print the same text hook rows wb play (or wb bench play, for a single Program) prints for the same time"
      - "A test whose Program has an error shows that error's console line in diagnostics, and the command fails"
      - "A test shows two runs of the same commands print identical output (determinism)"

  - title: "wb run on the command line: flags, the stdin loop, script mode and exit codes"
    ref: cli
    blockedBy: [host]
    desc: |
      Why: the headless page is a library; wb run is its thin executable, what agents and scripts/guide-trial/check.sh call.

      What: `wb run <file> [--layouts] [--size <w>x<h>]... [--diagnostics] [--book]` in crates/wb-cli/src/run.rs: gathers the files as wb bundle does (expose that gathering from wb-commands so both use one function, and wb run opens exactly what a bundled page carries), opens the headless page, prints names, reads stdin a line at a time, prints each command's block and exits by the house table (project/2026-12-08-wb-run-design.md section 5: 0 clean, 1 a failed command or a file that does not check, 2 usage or an unparseable script line by number, 3 a budget, 4 unreadable, 5 environment). When stdin is not a terminal, the first failed command stops the run with `stopped at line <n>: <k> lines not run`; at a terminal it continues. --diagnostics and --layouts are one-command shorthands run before stdin; --book is wired by its own leaf. wb help run (and wb run --help) answers from wb-commands' help pages, with an example script, per project/agents/cli-design.md.

      Already decided: wb-cli gains a wb-core dependency and dispatches run before run_cli, because wb-commands cannot depend on wb-core (wb-core depends on it).

      Seams: crates/wb-cli (owns src/run.rs, tests/it/run.rs), crates/wb-commands (bundle.rs gathering, help pages, the primer listing run).

      Out of scope: the commands themselves.
    criteria:
      - "Binary tests in crates/wb-cli/tests/it/run.rs cover each exit code, the stop in script mode, and a script of comments, @T lines and a wb: line"
      - "wb run --help shows an example script and the exit codes"

  - title: "The book's verbs headless, and the edit of a Program literal at T"
    ref: bookverbs
    blockedBy: [host]
    desc: |
      Why: the book's links name wb run's commands (project/2026-12-08-book-design.md section 3 and its correction), so headless must do what a click does; and arm A (project/2026-12-08-guide-trial-arm-a-findings.md item 6) found a slider-only workbench untestable because a log has no entry for a Program edit.

      What: in crates/wb-core/src/headless/book_verbs.rs, the book's verbs executed as the page does them: open (picker or Presets), set param= (a slider release: one undo step), set path= (a builder literal by key path, as a Control with to: or a Grip writes it: the edited text settles at once and the run takes it in place at the current T, printed as an edit row), control (through the generated form's node, as examples/play_controls.rs drives it: value, press, index with hold), action, show, reveal (prints the selected lines), edit (one undoable edit; a text that does not check fails the command with its findings), play log= (plays a run log from its start), book (prints the page's heading and links), ask (a note: not run headless). Names follow the book's resolver: bare in a single Program, <part>.<name> in a workbench file.

      Seams: wb-book's resolver for name checks (reuse, do not copy), Session::commit and the write-back paths (wb-core live_bench/control_to.rs, Texts), wb-run's rebuild input (the record must replay through an edit).

      Out of scope: view gestures (their own leaf).

      Risks: the epidemic workbench of arm A may not be in the repo; use a fixture with a to: slider and say so.
    criteria:
      - "A test sets a to: slider's literal at T = 2 on a slider-only workbench and the next wait shows the outputs moved; the written record replays clean with wb play --replay"
      - "A test runs every link of examples/lens-bench/book/quick-start.md as a line and each succeeds"
      - "examples/play_controls.rs is removed and its dogfood script (scripts/control-to-dogfood) uses wb run, with its README updated"

  - title: "Gestures on views through the core's own routing: press, hold, release, drag, key"
    ref: gestures
    blockedBy: [host]
    desc: |
      Why: jKEgqR (b): wb play --input sends records straight to inputs, so a view's send, hold, grip and drag are never exercised and a pad wired to the wrong index passes everything. Gestures must be the person's: the element they see, routed through Live as the page routes it.

      What: in crates/wb-core/src/headless/gestures.rs, press, hold (with for=), release, drag (to= or path=, steps=) and key (code=, for=), each addressed per project/2026-12-08-wb-run-design.md section 3: el=<view>/<key path> on the view's rendered DomNode tree, label="<text>" (an ambiguous label is an error listing each match by key path), or view= with at=<x>,<y> in the frame's units (pixels for an unframed view). Each builds the Event the page builds (node id, kind, the point in the marked box, the box size) and sends it through Live::event or SessionRun::bench_event; keys go through the core's key table (KEY_DOWN, KEY_UP, the lock and its first GESTURE). Also expect out=, expect text= has= and expect diag= (section 2), so a script can fail on what a gesture did.

      Seams: wb-ui's land.rs (frame units to pixels), hold.rs, drag.rs, keys.rs; Live and LiveBench events. A drum-pad fixture (pads as hold(<input>, <index>) elements) is written for the criterion.

      Out of scope: audio levels and shots.
    criteria:
      - "A drum pad fixture wired to the wrong index fails a wb run script that presses the pad by its label and expects the right voice (jKEgqR criterion 1Ku)"
      - "A test drags a Grip of Lens Bench's section view in frame units and the edit row shows the literal written"
      - "A test holds an FM synth keyboard key for 0.5 s by its label and the part's text hook shows the note held, then released"

  - title: "Audio levels and shots at T"
    ref: audioshot
    blockedBy: [host]
    desc: |
      Why: jKEgqR (a) and (c): wb preview draws only on hand-written samples, never on the state a run reaches, and nothing reports whether a synth makes sound.

      What: in crates/wb-core/src/headless/audio.rs, the run's blocks pulled on the virtual clock (SessionRun::pull_audio at the run's rate), the audio command printing peak and RMS in dB since the last read, an audio row after each command that moved the clock, a warning when a Program with an audio clock produced only silence, and expect audio= (sound or silent). In shot.rs, shot file= [pane=]: a panel as a PNG (wb-panel's picture), a view as its SVG markup in <f>-<pane>.svg, a text-hook part as text, on the run's state at T; a GPU surface as its CPU reference pixels (as wb gpu computes them) or listed as not drawn when that is too slow (measure; say which).

      Already decided: no rasterizer dependency (a PNG of an SVG view is parked unless Ben rules otherwise in the design doc's rulings section).

      Seams: wb-core live/audio.rs and live_bench/audio.rs, wb-panel's picture, wb-commands' gpu_reference.rs (the surface pixels; reach it through a function wb-commands exposes, since wb-core already links wb-commands).

      Out of scope: playing sound on a device.
    criteria:
      - "A silent synth fixture shows a warning in wb run, and expect audio=sound fails on it (jKEgqR criterion pQb)"
      - "An FM synth keyboard key held for 0.5 s gives a peak above -40 dB in the audio row"
      - "A shot of Lens Bench after a drag writes the panel PNG and the view SVG, and the SVG holds the moved element"

  - title: "Layouts per size: dock, pane sizes and every panel box that does not fit"
    ref: layouts
    blockedBy: [host]
    desc: |
      Why: Ben (2026-12-08): the kit does its own layout, so it can print overlap and wrapping per screen size; qwen's epidemic WB007 (a panel overflowing an 806 px pane) passed its own wb preview at the default cell. Ben also ruled that layout findings are information, never a failing exit, unless the author declared the box must fit; then a warning.

      What: in crates/wb-core/src/headless/layouts.rs, the layouts command and wb run --layouts: for each size (default 390x844, 720x900, 1440x900; --size or size= adds others) the dock (narrow below NARROW_PX or its splits) and each pane's pixel size; each panel solved at its pane's size by wb-panel with its overflowing, wrapping, clipped, squeezed and overlapping boxes and the tried fix; each framed view's elements landing outside its box; each HTML-flow view listed as unmeasured. The header says text widths are the monospace upper bound. Severity: a note, except a box sized .fit that overflows or a .px(n) box the cell squeezes, which is a warning; the page's WB007 (wb-core live/panel_findings.rs) follows the same rule. Never a failing exit. The chrome's sizes (the bar, a tab strip) become constants in wb-core's chrome with a test holding web/host.css to them, as panel_style() is held.

      Seams: wb-core chrome/dock_model.rs, dock_draw.rs, live/panel_findings.rs; wb-panel's inspect and report; web/host.css (only if the constants test needs a value made explicit there). Check the design doc's rulings section for Ben's answer on a declared minimum.

      Out of scope: HTML-flow measurement (the bridge, JeBOAg).
    criteria:
      - "A test lays Lens Bench out at the three default sizes and prints the dock mode and each pane's size"
      - "A fixture panel overflowing at 390 px prints a note and exits 0; the same panel with a .fit box prints a warning and still exits 0"
      - "WB007 in the page is a warning only for a .fit or squeezed .px box, held by a wb-core test"

  - title: "Book pages run headless: wb run --book"
    ref: bookrun
    blockedBy: [bookverbs, cli]
    desc: |
      Why: the book trial found no author could see what a link does (project/2026-12-08-book-design.md section 5, "Later"). The design named it wb check --book-run, but wb check lives in wb-commands, which cannot reach wb-core's headless page (wb-core depends on wb-commands), so it is spelled wb run <file> --book (project/2026-12-08-wb-run-design.md section 9).

      What: wb run <file> --book runs each page of the book/ beside the entry on a fresh headless session, its links in document order as lines, and prints each link's block; a link refused or trapping at run time fails the run (exit 1) naming the page, line and link. ask links are notes. guide and kit/bench/BOOK.md say to run it.

      Seams: wb-book's reader for the links in order; the CLI leaf's run.rs (add the flag); AdtNby, whose remaining work names --book-run (the main thread updates it).
    criteria:
      - "wb run examples/lens-bench/lens-bench.bench --book exits 0 and prints a block per Quick Start link"
      - "A fixture book whose link is refused only in the state its page reaches fails with the page and line named"

  - title: "The agent's run verb, and --input retired"
    ref: agent
    blockedBy: [gestures, bookverbs]
    desc: |
      Why: one command set includes the in-page agent's verbs; the agent's play(until, inputs) passes raw --input rows, which test nothing a person does (jKEgqR). Ben prefers a smaller API surface: retire a mechanism a new one covers.

      What: wb-agent gains a verb run(lines: [String]) that runs wb run's commands on a headless page of the agent's document (wb-core session/agent_world.rs reaches headless::Page directly, both in wb-core) and answers the printed blocks (cut as results are); the prompt names it in place of play's inputs. Then --input leaves wb play and wb bench play (DyX5m2's rows), with the guide's testing page, the agent's play verb and their tests moved to run lines.

      Seams: crates/wb-agent (VERBS, host_decls, prompt; tests/it/prompt.rs holds them together), crates/wb-core/src/session/agent_world.rs, crates/wb-commands (play_args.rs, wb_play.rs, bench_play.rs), guide/topics/testing.md.
    criteria:
      - "A wb-core agent test presses a view element through run([...]) and reads the change in the answer"
      - "wb play --input is a usage error naming wb run, and no test or guide page uses it"

  - title: "The guide and check.sh use wb run"
    ref: guide
    blockedBy: [cli, gestures, audioshot, layouts]
    desc: |
      Why: V4YhK9: a leg could pass its own check and fail ours on a diagnostic only the live page computes; the guide must name the check we run. jKEgqR: the guide's "done when" should ask for a gesture-driven run.

      What: guide/places/shell.md teaches wb run (a short section, a placeholder script as in project/2026-12-08-wb-run-design.md section 10, placeholders not examples) and its "done when" asks for one script with a gesture, an expect and diagnostics; guide/topics/testing.md's slider-only advice becomes set path=. scripts/guide-trial/check.sh step 3 calls wb run <entry> --diagnostics --layouts < /dev/null (no error row; layout rows never fail a leg), keeping sleepy only for console errors and the screenshot; its README says so.

      Seams: guide/ token budgets (project/2026-12-08-wb-bootstrap-design.md, "Token budgets"); scripts/guide-trial/test.
    criteria:
      - "check.sh's own tests show a leg with only a layout note passing step 3 and a leg with an error row failing it"
      - "guide/places/shell.md names wb run in its done-when line, within its token budget"

  - title: "Live dogfood of wb run: three blind legs catch planted defects"
    ref: live
    blockedBy: [guide, agent, bookrun]
    desc: |
      Why: the stage's definition of done (AGENTS.md "Dogfood our own designs"); the main thread runs it.

      What: the paper dogfood's three tasks (FM synth keyboard, Lens Bench Grip, the slider-only epidemic workbench) run by blind legs (two Sonnet, one Haiku) with the built wb run and the guide, each workbench with a planted defect the leg does not know of: a pad or key wired to the wrong index, a silent synth, a to: slider writing the wrong field. Record per leg: tokens in/out, wb calls errored/ok, wall, and whether its script caught the defect.
    criteria:
      - "A dated findings doc reports each leg's metrics and whether its script caught the planted defect"
      - "At least two of three legs' scripts fail on their planted defect and pass on the fixed workbench"
```
