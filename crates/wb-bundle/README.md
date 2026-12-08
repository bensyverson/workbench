# wb-bundle: the single-file page

Builds the one HTML file that holds the whole page: the thin layer's files (`web/`), the core's wasm as base64 (a `<script id="wb-wasm">`; when it carries `data-encoding="gzip"` the page inflates it with `DecompressionStream` before it instantiates, `web/boot.js`; `build` does not write that yet, see the leaf `f4Up83`), and the Bench documents the page opens. It opens from `file://` and runs in a published artifact. One builder serves two callers: `wb bundle` in the terminal ([wb-commands](../wb-commands/README.md)) and the page's own download button (through [wb-core](../wb-core/README.md), which is handed the wasm bytes the page already holds). Builds for `wasm32-unknown-unknown`; depends on `wb-base` only (its `base64`).

```rust,ignore
let html = wb_bundle::build(&wasm_bytes, &[wb_bundle::Doc { name: "a.bench", text: "bench 1\n", package: None }], None);
```

## API

| Item | Does |
|---|---|
| `build(wasm, docs, title) -> String` | `web/index.html` with its three markers filled (the stylesheet, the data (`#wb-wasm` base64, `#wb-docs` JSON) and one module script) and its `<title>` set: `title`, else the first Program document's stem, else `Bench` |
| `join_modules(files)` | concatenates the modules in dependency order, dropping each one-line `import` and a leading `export ` |
| `Doc { name, text }` | a document; the first is the one the page opens |

## Invariants

- **Output is a pure function of its inputs**: the same wasm and documents give the same bytes.
- **The web files are embedded at compile time** (`include_str!` of `web/`), so a change to `web/` rebuilds this crate, and a bundle never reads the disk.
- **Web modules obey the join rules**: imports are one line each and start at column 0; `export` is only ever a line's first word; no two modules declare the same top-level name.
- **Documents are JSON in a `<script>`**, with `<` escaped, so no text can close the element.

## Traps

- **The page shows a blank screen after a `web/` edit** → a module broke the join rules (a multi-line import, or two modules sharing a top-level name); run `wb bundle` and `node --check` the module script (the `wb-cli` bundle test does). (confirmed 2026-12-04)
- **The bundled page says "The page could not start: Can't find variable: <name>"** → a `web/` module imports a file that `MODULES` in `src/lib.rs` does not list (a new module must be added there, before its importers; a test now checks it). (confirmed 2026-12-06)
- **A bundled page's tab says `Bench`** → `build`'s third argument is the title: `Some(text)`, or `None` for the first Program document's file stem (`Bench` only with no Program). It is HTML-escaped. `wb bundle --title` and the page's download both go through it. (confirmed 2026-12-08)
