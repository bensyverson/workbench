# kit/test

Tests that hold across the whole kit rather than one module: `browser-safe.test.js` (code in `kit/` outside `test/` and `prerelease/` imports no Node built-in, no bare specifier and no dynamic import, because it also runs in the page), `layering.test.js` (which module may import which), `retired-words.test.js` (no message or label of the kit says "glue" or calls the retired composing function), and `verify-lowering.js`, which `npm test` preloads to turn on `switches.verify` ([kit/lower](../lower/README.md)).

## Traps

- **`browser-safe.test.js` fails on the text `import(` in a string or template literal, such as a diagnostic message** → word it "a dynamic import expression", or fix the test to skip strings. Vendored acorn is not scanned; `kit/package/test/vendor.test.js` covers it. (confirmed 2026-11-25)
