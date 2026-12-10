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
| `declaration(set) -> String` | the JSON a Claude.ai artifact host's `declare_capabilities` needs for a capability set (`Capability::Downloads`, `Capability::Sample`, `Capability::Db`, `Capability::User`), in the host's order, each once: `{"downloads": true, "sample": {}}` for `PAGE_SET`, the set every page uses today. A published page must declare each capability it uses or it does nothing (`downloads` for Download and the Run view's Actions, `sample` for the Ask box). It lives here beside the page it describes, in a crate that builds for wasm as well as the host; `wb bundle` prints it as `artifact declaration: <json>`. `capabilities(&wb_host::CapabilitySet)` is the Program's side: the page's own set plus what each capability the Program uses needs of an artifact host (`wb_host::DEFS`: `host.store` adds `db` and `user`, `host.file.save` `downloads`), and `wb bundle` prints `declaration(&capabilities(&uses))`, so there is one function from the set to the declaration (`project/2026-12-08-chapter-2-converge.md`, agreement 9; bench/HOST.md) |
| `Doc { name, text }` | a document; the first is the one the page opens |

## The CDN loader (`loader`, `wb bundle --loader`)

For a place that blocks a 10 MB page it must read (Claude.ai) but allows `<script src>` from jsDelivr's npm path (`project/2026-12-08-claude-ai-probe-findings.md`). `loader::package(wasm)` returns the files of the npm package `@bensyverson/wb`, versioned as the release (`CARGO_PKG_VERSION`, the workspace version): `package.json` (its `files` list is `page.js` and `core.js`), `page.js` (a prelude that adds the stylesheet and the held-element filter, then the same joined modules the single-file page holds) and `core.js` (`globalThis.wbCoreBase64 = "<base64 of the raw wasm>";`, which `web/boot.js` reads before any `#wb-wasm` element; never a fetched `.wasm`, which `connect-src` blocks). `loader::page(docs, book, title)` (a `Result`) is the page an agent writes whole: a root element, each file as plain text in its own `<script type="text/plain" data-wb-doc="<path>">` element (the name; `packages/<label>/<path>` for a package's file; `book/<file>` for a book page; one newline right after the open tag is not text; `docsOfPlain` in `web/docs.js` maps them to the same list `#wb-docs` holds, and `web/boot.js` reads them when present, else `#wb-docs`), then `<script src=".../core.js">` and `<script type="module" src=".../page.js">`, both pinned to the exact version (about 0.5 KB with one small file; 5.3 KB for `examples/fields-live/domain-warp.bench`). Plain text cannot hold `</script` or `<!--` (the first ends the element, the second changes how the parser finds the end), a carriage return (the HTML parser turns CR and CRLF into LF, so a hashed package file would fail its hash on the page) or a NUL (it becomes U+FFFD): a file with any makes the loader refuse by name (`wb bundle --loader` exits 1, writes nothing) and points to the single-file page, which escapes it. The text is never altered, so a page never silently truncates. `wb bundle <file> --loader --out <folder>` writes `loader.html` and the three package files flat into an existing folder; `npm publish` there publishes only the package (the `files` list). The core is raw base64, not our gzip: jsDelivr compresses on the wire and the page need not inflate. `scripts/loader-e2e/check.mjs` boots the written page in node from the package files and checks its Download and that its documents equal the single-file page's `#wb-docs` for a workbench with a package and a book page (`crates/wb-cli/tests/it/bundle_loader.rs` runs it, and boots a hand-written loader with no escaping too).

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
