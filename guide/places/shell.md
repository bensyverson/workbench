# In a shell

You write files, check them with `wb`, and hand back one HTML page that opens from disk.

## Install

If `wb` is on your PATH (`command -v wb`), use it and skip this: it holds the core the page runs on. Otherwise install the build these docs describe (`<VERSION>` is the repo's `VERSION` file), after the person says yes:

```bench-shape
curl -fsSL https://github.com/bensyverson/wb/releases/download/v<VERSION>/install.sh | sh
```

It puts `wb` in `~/.local/bin` and says how to reach it. No release for your machine: build it (Rust), core first.

```bench-shape
git clone https://github.com/bensyverson/workbench <wbrepo>
cd <wbrepo>
cargo build --release --target wasm32-unknown-unknown -p wb-wasm  # the core
cargo build --release -p wb-cli                                   # target/release/wb, holding it
```

`wb <verb> --help` gives each verb's flags, output and exit codes. Read it instead of guessing.

## Set up

Copy `guide/skeleton/` and work from inside it. `use <package>` finds `packages/<package>/` beside the file or above it; `view`, `workbench`, `units` and `shade` are built in. After every package edit: `wb package hash packages/<package>`. If your harness refuses that line, run it from a one-line script.

## The loop

**`wb bench check <program>.bench`**: `ok <file>`, or rows `<file>:<line>:<col> <CODE> <message>` with a `tip:`. Fix the first. Check the Program file: a package file alone makes every `export` A054. Finish with `--deny-warnings`. `wb bench build` also runs your `check` hook.

**`wb bench play <program>.bench [<log>.json]`** prints `init` (hash, your `text` hook, outputs), then each `@ <T>` step. Same inputs, same hashes. A `.demand` clock steps only on an input; `--until <seconds>` runs a ticking one. A trap exits 1. A workbench file: `wb play`. Logs: `guide/topics/testing.md`.

**`wb run <program>.bench < <script>.txt`** opens the file as the page does, with no browser, and runs a script piped in, on a clock only a command moves: a line is `[@<T>] <verb> <arg>=<value>`, `#` comments. `names` lists what you can address; a wrong verb lists the verbs. It ends `<n> ok, <n> failed, <n> cascaded` (exit 1 on a failure; a failed gesture makes the rest `cascaded`: fix the first). `--diagnostics --layouts` add the page's own checks (layout findings are information). Each verb's arguments, units and windows: `wb help run-verbs`.

```bench-shape
names
@<T> hold el=<element from names>
release
wait for=<seconds>
expect out=<output> value=<json>             # a float: within=<n>
shot file=<name>.png
expect text=<pub let> has="<text hook words>"
set path=<program>.<key path> value=<literal>
diagnostics
```

**`wb preview <program>.bench [<view>]`** lays out each view and panel on each `preview` sample. A view prints a summary, its gestures and render findings (W007, G008); a panel its boxes and `problems: none`, or each problem (exit 0). Needs a `preview` entry.

**`wb bench at <program>.bench <line>:<col>`** (or a `<name>`): its type and what fits there.

**`wb check <workbench>.bench`** (composing only): `checked <file>: …`.

**`wb bundle <program>.bench --out <page>.html`** prints `wrote <page>.html (…)` and `artifact declaration: <json>` (`guide/places/artifact.md`). It checks first: an error refuses (exit 1, no page). A package it cannot find: `--package packages/<package>`.

## Hand it back

Open the page from disk or give its full path. Sound starts after the first click or key.

Done when: `check --deny-warnings` is `ok`, one `wb run` script with a gesture, an `expect` and `diagnostics` exits 0 (`guide/topics/testing.md`), `wb preview` exits 0, the page is written, and the book is offered and a Quick Start written (`guide/topics/book.md`).
