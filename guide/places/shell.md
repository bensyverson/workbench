# In a shell

You write files, check them with `wb`, and hand back one HTML page that opens from disk.

## Install

If `wb` is on your PATH (`command -v wb`), use it and skip this; use the `<core.wasm>` you were given. Otherwise build both (needs Rust). A release will embed the core and drop `--wasm`.

```bench-shape
git clone https://github.com/bensyverson/workbench <wbrepo>
cd <wbrepo>
cargo build --release -p wb-cli                                   # target/release/wb
cargo build --release --target wasm32-unknown-unknown -p wb-wasm  # <core.wasm> = target/wasm32-unknown-unknown/release/wb_wasm.wasm
```

`wb <verb> --help` gives each verb's flags, output and exit codes. Read it instead of guessing.

## Set up

Copy `guide/skeleton/` and work from inside it. `use "<package>"` finds `packages/<package>/` beside the file or above it; `view`, `workbench`, `units` and `shade` are built in. After every package edit: `wb package hash packages/<package>`. If your harness refuses that line, run it from a one-line script.

## The loop

**`wb bench check <program>.bench`**: `ok <file>`, or rows `<file>:<line>:<col> <CODE> <message>` with a `tip:`. Fix the first, check again. Check the Program file: a package file checked alone makes every `export` A054. Finish with `--deny-warnings`. `wb bench build` also runs your `check` hook.

**`wb bench play <program>.bench [<log>.json]`** runs `init`, then `step`:

```bench-shape
init  hash <sha256>
  text
    <your text hook>
  out <output> = <json>
@ <T>  hash <sha256>  inputs <log indexes>
ran to <T>: <n> steps
```

Same inputs, same hashes. A `.demand` clock steps only on an input: with no log you see `init` alone (`--program <name>` picks the Program; with a log, the log's `"program"` does). `--until <seconds>` runs a ticking clock. A trap prints its place and exits 1. For a workbench file use `wb play`. Logs: `guide/topics/testing.md`.

**`wb preview <program>.bench [<view>]`** lays out each view and panel on each `preview` sample. A view prints a summary, its gestures and render findings (W007, G008), and its markup with `--markup`; a panel its boxes and `problems: none`, or each problem with a fix that was tried (a note: exit 0). Needs a `preview` entry.

**`wb bench at <program>.bench <line>:<col>`** (or a `<name>`): its type, range, doc, declaration and what fits there.

**`wb check <workbench>.bench`** (composing only) prints `checked <file>: workbench <name>: <p> parts, <w> wires, …`.

**`wb bundle <program>.bench --wasm <core.wasm> --out <page>.html`** prints `wrote <page>.html (…)`, about 10 MB. It checks first, as `wb bench check` does: an error prints the findings and refuses (exit 1, no page). A package it cannot find: `--package packages/<package>`.

## Hand it back

Open the page from disk (`open`, `xdg-open`) or give its full path. The editor holds the Program text; sliders and handles write numbers back into it. Sound starts after the first click or key.

Done when: `check --deny-warnings` is `ok`, a play shows the task working (`guide/topics/testing.md` if only sliders drive it), `wb preview` exits 0, and the page is written.
