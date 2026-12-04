# scripts/slice-artifact: the kit page and its agent as a Claude artifact

Builds [the thin slice](../../project/2026-12-01-thin-slice-plan.md)'s artifact: the kit page running [`examples/survey`](../../examples/survey), with [the box a person asks Claude in](../../kit/page/host/README.md#asking-claude). No bundler: the kit's modules are the page's sibling files ([the platform findings](../../project/2026-12-01-slice-platform-findings.md)).

## Build

```sh
node scripts/slice-artifact/build.js <new folder>          # the file list with sizes, by group, and the capabilities
node scripts/slice-artifact/build.js <new folder> --json   # {root, page, capabilities, groups: [[{path, size, contentType?}]]}
```

The folder must be new or empty. It holds `index.html` (the page to publish), every module its imports reach, `host.css`, `kit/workbench/README.md` (the page fetches it for the prompt), the kit's `LICENSE`, the vendored parser's `LICENSE`, survey with its packages, and the local files below. Exit codes: 0 done; 2 bad invocation, or a folder with something in it.

### The gallery

```sh
node scripts/slice-artifact/build.js <new folder> --gallery   # one page, a picker over every composition in examples/gallery/gallery.json
```

Same folder as the survey slice, with the kit page once and, for each composition, its workbench file and the packages beside it under `gallery/<name>/`. A manifest entry with a `preset` is one package played alone, opened as `?packages=gallery/<folder>/&preset=<preset>`, and each package folder is built once (`sharedFolders` in `gallery.js`): a preset entry whose `path` is a package a workbench entry imports shares that copy (`lens-bench-*` play `gallery/lens-bench/lensbench/`), and preset entries over one other path share the first one's folder. The build leaves out, to stay under the platform's 511 files a version: the entries in `LEFT_OUT` (`gallery.js`; they stay in the manifest and the repository), and each package's `refusals` modules, which the page never runs, with their `refusals` and `files` entries in the copied `wb-package.json`. A package with an `origin` is copied whole, refusals and manifest as they are, so what arrived unmodified does not read as modified (none in the gallery has one; each such package costs its refusal files). The count is 486 listed files, 487 with the page (`build.js <folder> --gallery --json`, 2026-12-03); the tests hold the listed files to 490. `index.html` is titled "Workbench Gallery": a select in the kit page's header bar (grouped by the entry's `group`) and the entry's `about` line. The choice is the plain `#name` hash; changing it reloads the page, and an unknown or empty hash opens the first entry. Names are ASCII letters, digits and hyphens, and not `settings`, `sidebar`, `customize`, `upgrade`, `downloads` or `comment-*` (`checkManifest` in `gallery.js`). The capabilities are the slice's. The manifest and what is in it: [examples/gallery](../../examples/gallery/README.md). Locally, serve it as below and open `local-fake.html#<name>`; a CPU-tier workbench (the strings legs) takes several seconds to compile before it draws.

## Publish

`index.html` is the page: a title, a stylesheet link and body content, since the publisher wraps it in its own document. Every listed file is a sibling file at its listed path, relative to the folder, with its `contentType` where one is given. The build gives one to every file whose extension the publisher infers none from (`contentTypeOf` in `layout.js`): `.mjs`, `.md`, and any other text, such as a package's data file of kind `text` under an extension of its own (`.peg`), as `text/plain`; the file keeps its path, which is what the manifest lists and the page fetches. A call takes at most 255 files, so each group is one publish; the first creates the artifact and the rest add to it. Capabilities: `{ sample: {}, downloads: true }` (`downloads` for the Run view's Actions section; the local stand-in `claude` saves through a Blob link and refuses a type the real one does not allow, which the page then saves inside a zip). The local files are not listed and are not published.

## Serve it locally

Serve the built folder, not the repository, so a file the build missed is a 404:

```sh
node scripts/serve/serve.js 8794 <folder>
# http://127.0.0.1:8794/local-fake.html   the page with a stand-in claude (fake-claude.js)
# http://127.0.0.1:8794/local.html        the page with no claude: no box
```

Neither has the platform's content security policy.

**The stand-in** picks its script by a word in the request: `wait` (goes on until Stop), `break` (a text that does not build), `limit`, `refuse`, `offline`, `bug`, `gone` (the error codes), and anything else reads the file, adds a sample and changes the rover's speed. `?use=null` and `?tools=no` take the box away; `?delay=<ms>` sets the pace (500).

| File | Holds |
|---|---|
| `build.js` | reads and writes; prints the list |
| `layout.js` | the import graph, the groups, the pages |
| `gallery.js` | the gallery manifest's rules, each entry's query, the picker page |
| `fake-claude.js` | the local stand-in for `window.claude` |

## Traps

- **A new module under `kit/` fails the gallery test's 490-file headroom (the tree stood at 490)** → put the code in an existing module, or make room in the build first. (confirmed 2026-12-03)

- **The platform refuses a version over 511 files ("manifest exceeds 512 entries"): the gallery build was 1,001** → a new entry or package file adds to the count; check `build.js --gallery --json`, and add to `LEFT_OUT` rather than copying a package twice. An import through a module's `index.js` publishes everything it re-exports: import the module (`kit/agent/scope.js` does). (confirmed 2026-12-03)

- **`sleepy shot --wait-for wb-view` times out on a gallery entry with no custom view (the strings legs)** → wait on the status text instead: `js:!/starting|loading/.test(document.getElementById('status').textContent)` with `--budget 60000`. (confirmed 2026-12-01)

- **A new `import.meta.url`, `fetch` or page-side `import()` of a kit file is not an import** → add it to `ROOTS` or `FETCHED` in `build.js`, and run the built folder alone. (confirmed 2026-12-01)
