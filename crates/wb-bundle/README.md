# wb-bundle: the single-file page

Builds the one HTML file that holds the whole page: the thin layer's files (`web/`), the core's wasm, gzipped, as base64 (a `<script id="wb-wasm" data-encoding="gzip">`; the page inflates it with `DecompressionStream` before it instantiates, `web/boot.js`), and the Bench documents the page opens. It opens from `file://` and runs in a published artifact. One builder serves two callers: `wb bundle` in the terminal ([wb-commands](../wb-commands/README.md)) and the page's own download button (through [wb-core](../wb-core/README.md), which is handed the wasm bytes the page already holds). Builds for `wasm32-unknown-unknown`; depends on `wb-base` only (its `base64`). The gzip is our own (`src/gzip.rs`, no crate): LZ77 with lazy matching and one fixed-Huffman block in a gzip member with a CRC-32. It runs in the page too (the download button goes through `build`).

```rust,ignore
let html = wb_bundle::build(&wasm_bytes, &[wb_bundle::Doc { name: "a.bench", text: "bench 1\n", package: None }], None);
```

## API

| Item | Does |
|---|---|
| `build(wasm, docs, title) -> String` | `web/index.html` with its three markers filled (the stylesheet, the data (`#wb-wasm` base64, `#wb-docs` JSON) and one module script) and its `<title>` set: `title`, else the first Program document's stem, else `Bench` |
| `join_modules(files)` | concatenates the modules in dependency order, dropping each one-line `import` and a leading `export ` |
| `declaration(set) -> String` | the JSON a Claude.ai artifact host's `declare_capabilities` needs for a capability set (`Capability::Downloads`, `Capability::Sample`), in the host's order, each once: `{"downloads": true, "sample": {}}` for `PAGE_SET`, the set every page uses today. A published page must declare each capability it uses or it does nothing (`downloads` for Download and the Run view's Actions, `sample` for the Ask box). It lives here beside the page it describes, in a crate that builds for wasm as well as the host; `wb bundle` prints it as `artifact declaration: <json>`. Chapter 2 derives the set from the Program and extends this function (`project/2026-12-08-chapter-2-converge.md`, agreement 9) |
| `Doc { name, text }` | a document; the first is the one the page opens |

## Invariants

- **The core is always inlined gzipped**, even a stub of a few bytes; `web/boot.js` still reads an unencoded one (no `data-encoding`). The compressor's output is deterministic. Its tests inflate with a reference inflater written in the test and with the system `gzip`.
- **Output is a pure function of its inputs**: the same wasm and documents give the same bytes.
- **The web files are embedded at compile time** (`include_str!` of `web/`), so a change to `web/` rebuilds this crate, and a bundle never reads the disk.
- **Web modules obey the join rules**: imports are one line each and start at column 0; `export` is only ever a line's first word; no two modules declare the same top-level name.
- **Documents are JSON in a `<script>`**, with `<` escaped, so no text can close the element.

## Traps

- **A page is bigger than 12 MiB (the `wb-cli` tripwire) or the download is slow** → the compressor uses the fixed Huffman code only, so its output is about 15 percent over `gzip -9` (release core, 7,466,104 bytes: 2,957,096 against 2,572,873, 2026-12-08); cut the core first, then a dynamic block here. (confirmed 2026-12-08)
- **The page shows a blank screen after a `web/` edit** → a module broke the join rules (a multi-line import, or two modules sharing a top-level name); run `wb bundle` and `node --check` the module script (the `wb-cli` bundle test does). (confirmed 2026-12-04)
- **The bundled page says "The page could not start: Can't find variable: <name>"** → a `web/` module imports a file that `MODULES` in `src/lib.rs` does not list (a new module must be added there, before its importers; a test now checks it). (confirmed 2026-12-06)
- **A bundled page's tab says `Bench`** → `build`'s third argument is the title: `Some(text)`, or `None` for the first Program document's file stem (`Bench` only with no Program). It is HTML-escaped. `wb bundle --title` and the page's download both go through it. (confirmed 2026-12-08)

`build_with_book(wasm, docs, book, title)` is `build` with a book: each file of `book` is listed in `wb-docs` after the documents as `{"name":"book/<file>","text":...,"role":"book"}`; `build` is the same with none.
