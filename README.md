# Workbench Kit

**AI agents building a workbench:** start at [guide/SETUP.md](guide/SETUP.md), the guide for Bench and the `wb` tool.

A toolkit for building small, focused programming tools that run in a single web page.

A workbench pairs a small language for one kind of problem with an editor, an AI helper and a built-in book, all in one page. The kit is written once, in Rust: a parser, a checker and interpreters for Bench (the small language every workbench is written in), a typed IR, backends for wasm and GPU shader code, the run and the page's core. `wb` is the command line over it. The page itself is a thin layer of JavaScript in `web/`.

## Install

Requires the Rust toolchain pinned in `rust-toolchain.toml` (rustup reads it) and, for the page's tests and the scripts, Node 26 or newer.

```sh
npm install                 # dev tools (TypeScript, Node types) and the pre-commit hook
cargo build -p wb-cli       # the `wb` command: target/debug/wb
npm test                    # the web and scripts tests (they need the wasm builds the pre-commit hook makes)
cargo test --workspace      # the Rust tests
npm run typecheck           # tsc over web/ and scripts/
npm run test:prerelease     # slow suites, sweeps sampled (a few minutes)
npm run test:release        # the same with every sweep in full; run before a release
```

## Quick Start

A workbench is Bench files and the packages they use. [`examples/epidemic/`](examples/epidemic/README.md) is an outbreak model with five Controls, a chart and a readout. Each command runs from the repo root.

**1. Check it.**

```sh
target/debug/wb bench check examples/epidemic/epidemic.bench
```

```
ok examples/epidemic/epidemic.bench
```

**2. Run it.** `wb bench play` runs a Program's `init` and `step` and prints what they do.

```sh
target/debug/wb bench play examples/epidemic/epidemic.bench --program town --until 2
```

```
play examples/epidemic/epidemic.bench: Program `town`, clock demand, seed 0, engine tree
init  hash dda051f681eb05d21a7cf8af1421c6f53dd147862b3a2dd50f44ce0cfcf7b55c
  text
    peak on day 39: 3017 sick of 10000; 9411 recovered by day 160
…
```

**3. See a view with no browser.** `wb preview` lays out a panel or view and says what overflows.

```sh
target/debug/wb preview examples/epidemic/epidemic.bench
```

**4. Make the page.** `wb bundle` writes one HTML file holding the core and your Bench files (build the core first: `scripts/release-wb/build.sh`).

```sh
target/debug/wb bundle examples/epidemic/epidemic.bench --title "Epidemic explorer" --out epidemic.html
```

`wb --help` lists the rest, and `wb help topics` the guide's pages.

## Learn more

- [guide/](guide/README.md): what a model reads to build a workbench; [guide/SETUP.md](guide/SETUP.md) is where it starts
- [bench/README.md](bench/README.md): the language's specs (language, modules, views, workbench files, the book), the kit's own packages, and [the glossary](bench/GLOSSARY.md)
- [crates/wb-cli/README.md](crates/wb-cli/README.md): `wb`; [crates/wb-core/README.md](crates/wb-core/README.md): the core the page and `wb run` share
- [web/](web/): the page's JavaScript
- [project/](project/): dated plans, findings and decisions; the latest handoff is the newest `*-handoff-*` file there
- [AGENTS.md](AGENTS.md): the full list of docs, including the scripts

## Authors and license

Ben Syverson. License: [MIT](LICENSE).
