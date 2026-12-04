# kit/wb: find out what is wrong with a workbench

The one library behind [`wb`](../../scripts/wb/README.md) in a terminal and, later, `window.wb` in the page ([the draft and its rulings](../../project/2026-11-29-lab-api-and-cli-draft.md)). A loader env and a workbench's files go in; plain data comes out. No Node built-ins and no DOM, so it runs in both. Built so far: `open`, `play` (with what it reads at an instant), `check`, `show`, `preview`, `helpFor` and their rows.

## Usage

```js
import { open, play, format, exitOf, packagesOf } from "./kit/wb/index.js";

// env is kit/core's LoadEnv: { urls: { define, workbench }, makeUrl, importUrl, renderCheck }
const names = packagesOf(glueText);                       // the package folders to read: ["voice", "keys"]
const opened = await open({ glue: { path: "duo.js", text: glueText }, packages }, env);
const report = await play(opened, { seconds: 4, seed: 0 }, env);
format(report);   // the rows
// to send what a person would, each as --input takes it
await play(opened, { inputs: ["<T>:page.out.<control>=<json>"], state: true }, env);
// to see what the run did, ask play for it: report.read
await play(opened, { state: true, taps: ["<part>.out.<output>"], at: "<n>/<d>" }, env);
exitOf(report);   // 0, 1, 3 or 4
envelope(report); // the --json shape

// check and show also take a package folder, every file in it, and maybe one of its examples
const source = { package: { root: "<folder>", files }, example: "<example file>" };
const checked = await check(source, { seconds: 4 }, env);   // formatCheck, checkEnvelope, checkExit
const shown = await show(source, env);                       // formatShow, showEnvelope
helpFor("<topic or CODE>");                                   // the text, or null
```

| Call | Gives |
|---|---|
| `packagesOf(glueText)` | Each package name the workbench file imports or re-exports from, once (`kit/…`, paths and URLs are not packages): kit/core's `importedPackages`, which the page fetches by |
| `open(source, env)` | `{ target, roots, loaded }`: kit/core's `loadWorkbench`. `source.packages` is `{ <name>: { <path>: text \| bytes } }`; `source.roots` names each package's folder, for the files diagnostics point at (the name, by default). An imported name with no package is a `LOAD` diagnostic |
| `play(opened, { seconds, seed, inputs, state, taps, at, expired, uncaught }, env)` | A report; `read` only when `state` or `taps` asked. `state`: true, a part or a list of parts. Throws `BadRequest` (with a `remedy`) for what cannot be read or sent. `expired()` is asked before each frame; true cuts the play there. `uncaught()` is asked after the play: the messages of what the face heard thrown outside any call, listed as the page lists them (`LOAD`, source `page`), each once |
| `format(report)` | Rows: each diagnostic, stopped parts, running parts, views not run, what was played |
| `envelope(report)`, `failure(code, …)`, `errorRows(f)`, `exitOf(report)` | `{ ok, result, warnings }` or `{ ok: false, error: { code, exit, message, remedy }, result?, warnings }`; the codes and their exits are `ERRORS` |

| Call | Gives |
|---|---|
| `check(source, { seconds, seed, expired, uncaught }, env)` | `{ target, packages: [{ name, runtime, examples, refusals, tests: { declared, passed } }], plays: [{ of, played, parts, views }], diagnostics, cut }` |
| `show(source, env)` | `{ target, built, diagnostics, parts: [{ name, package, version, ports, params, frames, views }], wires, controls, edges, stacks, packages }`; `packages` (reference, Controls, views, examples, tests) when there are no parts |
| `helpFor(what)` | A code's meaning from the module that says it, or a topic; null for neither |
| `preview(source, { view, state, size, png }, env)` | A panel view laid out: `{ target, view, built, diagnostics, states: [{ name, size, clean, errors, root, diagnostics, problems, lines, pictures }], files: [{ path, png, problems, cut }] }`; `formatPreview`, `previewEnvelope` (no bytes), `previewExit`. Throws `BadRequest` for a view or state there is not |

## Preview

[`preview.js`](preview.js). Each state the panel's `previews` names, with its sample data, so no run is needed; `name: null` is the run's first snapshot, taken when there are none (a workbench file or an example; a package folder is then a `BadRequest`). The cell is `size`, else the state's, else 360x240. A load row is left out only when a state here says the same code at the same place (that preview, or the first snapshot's T), so what the load found later in the run stays; the panel's W008 and W011, said here again, are left out too. A package folder has no part, so its sends are not held to a part's declarations. `png` names the files; the face writes them. A name two pictures would share, case aside (state `a`'s second tab and a state `a-tab2`), takes `-2` and up for the later one. A state gets 32 pictures at most: its `undrawn` names the tabs past that, and a row says so.

**A tool's view** is `<tool>.view.<view>` (in its package folder, the view's name). Its states are its previews and nothing else: with none, W011, and no run stands in, so it previews where a workbench cannot run. What `checkTool` says that no state's rows do (W005, W009, W011) is listed with the load's diagnostics, in a folder too.

## Check and show

`check` holds a tool to its previews: through the load for a composing file that builds, and itself for a package folder or a file that does not build. `show` lists each loaded tool of a composing file with the addresses of its views (`tools` in `--json`), placed or not.

- [`check.js`](check.js): the load's diagnostics, then per package its examples and refusals (kit/package) and tests (kit/page), then a play of the workbench file and of every example of every package with a runtime (only the one asked for an example target). Each row is said once; one that only an example's play said ends its first line `[playing <package>/<example>]`. A test's diagnostic is placed in the manifest, with a remedy. A package whose examples fail has no tests run, and a refused example is not played. Tests that did not run (that, or a check the guard cut) leave `tests.passed` null, and the row says `<n> tests not run`. What was thrown outside any call is listed even when nothing was played. No input is sent.
- A workbench file target reads each package as the page does (listed files); a package target is read whole, so an unlisted file is `K005`.
- [`show.js`](show.js): each thing by the address `--tap`, `--state`, `--input` and a workbench file take; a family member by member; each Control with a `to` with the address it writes. [`placed.js`](placed.js): each part's frames with the extents of its record, every edge (each Dialect's own, then each `.edge`), and where each stacked view lands in its box (kit/workbench's `stackPlan`). [`target.js`](target.js) opens a package target; an example not in the manifest is a `BadRequest`.

## The report

```
{ target,
  played: { seconds, of, seed, inputs, cut: null | "wall_guard" | "halted" } | null,   // null: it does not build, or a part has no runtime (then `unrunnable`: those packages)
  diagnostics: [{ code, severity, source, message, fix?, file?, line?, part?, port?, member?, view?, T?, text }],
  parts: [{ name, state: "running" | "stopped", at: <T> | null, code? }],              // at null: stopped at init
  views: [{ address: "<part>.view.<view>", kind: "render" | "element", checked, why? }],
  read?: { at: <T>, asked?: <T>,                                                     // asked: only when the play was cut short of it
    state?: [{ part, state, text, stopped: { at, code } | null }],                    // state null: its init failed
    taps?: [{ address, kind: "event", records: [{ T, record }] } | { address, kind: "value", value }] } }
```

`seconds` and `of` (reached, asked) are null for a workbench with clock `"none"`. `text` is the row `format` prints. A row about a family member names it by its address, `<part>.<side>.<port>.<member>`, in place of the part.

## What is sent

[`inputs.js`](inputs.js) judges each `inputs` text before the play: the address (a part's Event input that no wire feeds, a param, an argument or a page Control), then the record or value, asked of a session of its own (`run.refusal`, and `page.controlProblem` for a keyed or part-local Control). They are judged in stamp order, and that session holds what came before: each earlier param is set and each earlier argument edit is installed as the page's release installs it (the text written, `session.install`), and with a param wire the session is first run to the stamp (a wall guard that fires on the way is a `BadRequest`: that input was not judged). So a later input is judged against the declarations, params and addresses in force then, and the first refusal is the earliest. What passes is the run's input log from the start (`createRun`'s `inputs`, as kit/page's `runTests` gives a test's records). With clock `"none"` the play runs the instant at 0 and then to each later stamp, and `--at` reads up to the last.

[`edits.js`](edits.js) holds the design changes:

- **A param** is the run's `param` input, judged by `run.refusal`; one a param wire sets is refused, since the wire sets it back.
- **An argument** is what a Grip's release and a `wb-edit` leave: the text written and installed, so the play's log holds the `rebuild` inputs the page's install logs (one a part), each carrying the new `text`. Judged by `page.writeProblem` (H011), write-back's own type check on the text in force, the Grammar's bounds, the written text's own load and `session.install`. A param sent later builds from that text (the play's `build` is kit/core's `replayBuild` of the log), so an edit holds exactly as it does on the page: through a param that takes its call away and brings it back, on every call of a loop that grows, and, written at a `$.<name>` argument, as that param's declared value. A param set before an edit that changes its declared value, or whose declaration no longer takes the value set, goes back to the declared one (the rebuild's `unset`, as the page's install gave it). The file itself is not changed. One that fails only as it applies is listed from the run's builds. An edit the page could take only as a new run is refused.
- **A Control with `to`** adds what its release writes (`page.controlWrites`), after its input's record if it has one. One that cannot be written back plays its input alone (the page lists H011); with no input it is refused.

## What is read

[`read.js`](read.js) judges what is asked and reads it; [`read-rows.js`](read-rows.js) prints it.

- The play and its diagnostics, parts and views are the whole length; then the run is taken back (`run.rewind`) to `at`, after every instant at or before it. With no `at`, it is read where the play ended. With no `seconds`, an `at` past the default is played to; one past a given `seconds` is a `BadRequest`, as is any `at` but 0 for a clock `"none"`.
- A play cut by the guard is not run on: it is read where it stands, and `asked` says what was asked.
- State is the run's, as data (a typed array is a list; `NaN` and the infinities are their names), and `text` is the Dialect's `text(state)`. Rows are a field each, under the paths a package test reads; the rows cut long ones and say so, and the data is whole.
- An Event output is tapped from the start (`createRun`'s `taps`): each record with its producer's instant, not its delivery. A value output is `run.output` at the instant. A family member is `<part>.out.<family>.<member>`.

## Where a diagnostic is

A `file` is named under its package's folder (`roots`), so it opens from where the face runs; the Program's own text keeps its name. That covers a package's own diagnostics and what composing finds in a package's module.

A run holds no files, so [`place.js`](place.js) reads the part's runtime module (the manifest's `entry.runtime`) for a run diagnostic that says what of the runtime it is about:

| About | `line` |
|---|---|
| a declared max (N002 past `events.<side>.<port>`) | that entry in the `events` of the `defineRuntime` object |
| a push (N018; N002 for a record a `to` member's input does not take) | the one line that names `events.<port>`; the `step` when several do, none does, or the module takes `events` apart, passes it on or reads it by a computed name |
| `init` or `step` (N002 for a state, N003, N004) | none: the file alone |

A line the text does not show (the `events` made elsewhere, a computed key) is left out, never guessed. N015 gets no file: its message names a Kernel's line, in the Program.

## What a play is

- The page's own session (kit/page/host's `createSession`), unlocked, fed 60 frames a second of workbench time by hand, with only the `inputs` asked. So the page's `H` codes come out beside the run's `N` codes and the load's.
- Every declared view of every part, placed in the layout or not, is fed by the page's view feed. A render view and a panel are run and judged by kit/view's check on each new snapshot (a panel's previews once, first); a custom element needs a DOM, so only its snapshot (and its reads, `H016`) is built, and it is listed as not run.
- A fault the load reported is not reported again by the play.
- The page's controls are listed as it lists them when it mounts, so a Control that cannot write back is `H011`.
- The frames are fed without yielding, so a package's timer runs only after the last one; a delayed timer never does.
- A part is `stopped` when the run says so (`run.stopped`).

As the page does, a face gives `open` only the files each manifest lists, so a file the manifest does not list changes nothing (kit/package's `K005` is for a check of the whole folder, such as `scripts/pkg-trial/check.js`). What it could not read goes in `source.problems`.

## Invariants

- Every decision about a workbench is here; a face only reads files, passes flags and prints.
- The same files, seconds and seed give the same rows, except where the wall guard cuts a play.
- No message holds a module's `data:` or `blob:` URL.

## Traps

- **An alias for `defineRuntime`, or `events` built by a function, costs a run diagnostic its line** → place.js reads the text only; the file is still given. (confirmed 2026-11-29)
- **kit/run has no list of a part's outputs and no coded refusal of a bad tap** → read.js reads the message of its plain Error (`tap '…`, `run.output:`); change both together. (confirmed 2026-11-30)
