# loader-e2e

Boots the CDN loader page `wb bundle --loader` wrote, in node, from the package files beside it: `node scripts/loader-e2e/check.mjs <folder>`. It follows the loader's own `<script src>` tags (a URL under the pinned jsDelivr path is served from the folder), runs `core.js`, imports `page.js` over the fake DOM of `web/test/`, waits for the editor to hold the first document, then presses Download and checks the single-file page it offers inlines the same core `core.js` carried. `crates/wb-cli/tests/it/bundle_loader.rs` runs it; `npm test` does not (it needs a written folder).

Not shown: a real browser's CSP and CORS for the module script, and the blob worker (the fake DOM has none, so the core runs on the main thread, with the same driver).

## Traps

- **The script fails with "usage"** → pass the folder `wb bundle --loader --out <folder>` wrote. (confirmed 2026-12-08)
