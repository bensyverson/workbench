# scripts/serve: the dev server the pages are opened from

One static file server for [the workbench page](../../kit/page/host/README.md) and the [debugger page](../../kit/debugger/README.md). It serves the repository root and sends `Cache-Control: no-store` on every response, so a page reload always runs the files on disk.

Why not `python3 -m http.server`: it sends no cache header, and a browser then keeps a module by heuristic freshness. The kit's modules are ordinary static imports, so the page cannot bust their cache itself, and after a kit change the page can run an old module and report an old error at an old line (the scrubber's `toQ` fix, 2026-11-28, was reported again from a stale `scheduler.js`). The host fetches packages and glue past the cache on its own, but the kit's own modules need the server.

```sh
node scripts/serve/serve.js          # 8765, the repository root
node scripts/serve/serve.js 8766     # another port
node scripts/serve/serve.js 8765 .   # another root
npm run serve                        # the first line
```

A request is `GET` or `HEAD` only; a directory serves its `index.html`, and a directory asked for without its trailing slash gets a 301 to the slashed URL (query kept), since the page's relative imports resolve against it, as `python3 -m http.server` does; a path that would leave the root is 404, including one that decodes `..` after the URL parser has run and one whose real path (`fs.realpath`) is outside the root, as a link to an outside file or folder is (a link that stays inside serves). A response's type comes from its extension (`.js` is `text/javascript`). Exit codes: 0 done; 2 the port is not a whole number from 0 to 65535. Tests: `test/serve.test.js` serves a temp folder and checks the no-store header, the index, the refusals, HEAD, a percent-encoded climb, links out of the root, and the slash redirect.

## Traps

- **The page stays on `starting…` or shows nothing for `?workbench=`** → give the path a leading slash (`?workbench=/examples/…`); without it, it resolves under `kit/page/host/`. (confirmed 2026-12-02)
