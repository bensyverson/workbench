# scripts/slice-artifact: the kit page and its agent as a Claude artifact

Builds [the thin slice](../../project/2026-12-01-thin-slice-plan.md)'s artifact: the kit page running [`examples/survey`](../../examples/survey), with [the box a person asks Claude in](../../kit/page/host/README.md#asking-claude). No bundler: the kit's modules are the page's sibling files ([the platform findings](../../project/2026-12-01-slice-platform-findings.md)).

## Build

```sh
node scripts/slice-artifact/build.js <new folder>          # the file list with sizes, by group, and the capabilities
node scripts/slice-artifact/build.js <new folder> --json   # {root, page, capabilities, groups: [[{path, size, contentType?}]]}
```

The folder must be new or empty. It holds `index.html` (the page to publish), every module its imports reach, `host.css`, `kit/workbench/README.md` (the page fetches it for the prompt), the kit's `LICENSE`, the vendored parser's `LICENSE`, survey with its packages, and the local files below. Exit codes: 0 done; 2 bad invocation, or a folder with something in it.

## Publish

`index.html` is the page: a title, a stylesheet link and body content, since the publisher wraps it in its own document. Every listed file is a sibling file at its listed path, relative to the folder, with its `contentType` where one is given. A call takes at most 255 files, so each group is one publish; the first creates the artifact and the rest add to it. Capabilities: `{ sample: {}, downloads: true }` (`downloads` for the Run view's Actions section; the local stand-in `claude` saves through a Blob link and refuses a type the real one does not allow). The local files are not listed and are not published.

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
| `fake-claude.js` | the local stand-in for `window.claude` |

## Traps

- **A new `import.meta.url`, `fetch` or page-side `import()` of a kit file is not an import** → add it to `ROOTS` or `FETCHED` in `build.js`, and run the built folder alone. (confirmed 2026-12-01)
