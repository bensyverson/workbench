# kit/wb: find out what is wrong with a workbench

The one library behind [`wb`](../../scripts/wb/README.md) in a terminal and, later, `window.wb` in the page ([the draft and its rulings](../../project/2026-11-29-lab-api-and-cli-draft.md)). A loader env and a workbench's files go in; plain data comes out. No Node built-ins and no DOM, so it runs in both. Built so far: `open`, `play` and `format`.

## Usage

```js
import { open, play, format, exitOf, packagesOf } from "./kit/wb/index.js";

// env is kit/page/host's LoadEnv: { urls: { define, compose }, makeUrl, importUrl }
const names = packagesOf(glueText);                       // the package folders to read: ["voice", "keys"]
const opened = await open({ glue: { path: "duo.js", text: glueText }, packages }, env);
const report = await play(opened, { seconds: 4, seed: 0 }, env);
format(report);   // the rows
exitOf(report);   // 0, 1, 3 or 4
envelope(report); // the --json shape
```

| Call | Gives |
|---|---|
| `packagesOf(glueText)` | Each bare name the glue imports, once (`kit/…` and paths are not packages) |
| `open(source, env)` | `{ target, roots, loaded }`: kit/page/host's `loadWorkbench`. `source.packages` is `{ <name>: { <path>: text \| bytes } }`; `source.roots` names each package's folder, for the files diagnostics point at (the name, by default). An imported name with no package is a `LOAD` diagnostic |
| `play(opened, { seconds, seed, expired, uncaught }, env)` | A report. `expired()` is asked before each frame; true cuts the play there. `uncaught()` is asked after the play: the messages of what the face heard thrown outside any call, listed as the page lists them (`LOAD`, source `page`), each once |
| `format(report)` | Rows: each diagnostic, stopped parts, running parts, views not run, what was played |
| `envelope(report)`, `failure(code, …)`, `errorRows(f)`, `exitOf(report)` | `{ ok, result, warnings }` or `{ ok: false, error: { code, exit, message, remedy }, result?, warnings }`; the codes and their exits are `ERRORS` |

## The report

```
{ target,
  played: { seconds, of, seed, inputs, cut: null | "wall_guard" | "halted" } | null,   // null: it does not build
  diagnostics: [{ code, severity, source, message, fix?, file?, line?, part?, port?, member?, view?, T?, text }],
  parts: [{ name, state: "running" | "stopped", at: <T> | null, code? }],              // at null: stopped at init
  views: [{ address: "<part>.view.<view>", kind: "render" | "element", checked, why? }] }
```

`seconds` and `of` (reached, asked) are null for a workbench with clock `"none"`. `text` is the row `format` prints. A row about a family member names it by its address, `<part>.<side>.<port>.<member>`, in place of the part.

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

- The page's own session (kit/page/host's `createSession`), unlocked, fed 60 frames a second of workbench time by hand, with no inputs. So the page's `H` codes come out beside the run's `N` codes and the load's.
- Every declared view of every part, placed in the layout or not, is fed by the page's view feed. A render view is run and judged by kit/view's check on each new snapshot; a custom element needs a DOM, so only its snapshot (and its reads, `H016`) is built, and it is listed as not run.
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
