# scripts/slice-probe: the kit page as an artifact's sibling files

Probe 1 of [the thin slice](../../project/2026-12-01-thin-slice-plan.md): does the kit page load as sibling files of a Claude artifact, run [`examples/survey`](../../examples/survey), and does `sample` run a page tool there?

## Build

```sh
node scripts/slice-probe/build.js <new folder>          # the file list with sizes, by group
node scripts/slice-probe/build.js <new folder> --json   # {root, page, groups: [[{path, size, contentType?}]]}
```

The folder must be new or empty. It holds `index.html` (the page to publish), the modules the page's imports reach, `host.css`, the kit's `LICENSE` at its root, the vendored parser's `LICENSE`, `probe.js`, survey with its packages, and `local.html`. Exit codes: 0 done; 2 bad invocation, or a folder with something in it.

## Publish

`index.html` is the page: it is written as a title, styles and body content, since the publisher wraps it in its own document. Every listed file is a sibling file at its listed path, relative to the folder, with its `contentType` where one is given. A call takes at most 255 files, so each group is one publish; the first creates the artifact and the rest add to it. `local.html` is not published. Capabilities: `{ db: {}, sample: {} }`.

## Serve it locally

`local.html` is `index.html` in a stand-in for the publisher's wrapper. Serve the built folder, not the repository, so a file the build missed is a 404:

```sh
node scripts/serve/serve.js 8794 <folder>    # then open http://127.0.0.1:8794/local.html
```

There is no `claude` locally, so the page shows its results and reports nothing.

## What it reports

The page shows its result, and writes it to the database doc `probe/results` (`ArtifactData`, `get`, collection `probe`, doc `results`) when the view has one. It is written again after Ask Claude and when a new error comes.

| Field | Holds |
|---|---|
| `at`, `userAgent`, `search` | when, where, and the query the kit was started with |
| `db`, `dbError` | `present`, `absent` or why; a refused write |
| `run` | `running`, `failed`, `timed out` (60 s) or `not loaded` (`loadError`) |
| `loadMs`, `statusText` | from the page's start to a settled status line, and that line |
| `diagnostics` | the page's list, 3 s after the status settled: `source`, `severity`, `text` |
| `errors` | uncaught errors, files that did not load, content security policy refusals |
| `stylesheet` | whether `host.css` applied |
| `sample` | after Ask Claude: `capability`, `limits`, `toolRan`, `toolCalls`, `answer` or `error.code`, `ms` |

| File | Holds |
|---|---|
| `build.js` | reads and writes; prints the list |
| `layout.js` | the import graph, the groups, the entry page |
| `probe.js` | the page's reporter, published as it is; it imports nothing |

## Traps

- **The kit page's `start()` returns nothing** → `probe.js` reads `#status` and `#diag`; a change to their wording or markup changes `runStatus` or `readPage`. (confirmed 2026-12-01)
- **A new `import.meta.url` or `fetch` of a kit file is not an import** → add it to `ROOTS` or the copied files in `build.js`, and run the built folder alone. (confirmed 2026-12-01)
