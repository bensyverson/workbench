# scripts/slice-artifact: the page-building rules, kept after the JS gallery

This folder once built [the thin slice](../../project/2026-12-01-thin-slice-plan.md)'s artifact: the kit page
running `examples/survey`, and later the gallery of every composition. The builds (`build.js`, `gallery.js`) are
deleted: they read the old `gallery.json`, which [c9a42b10](https://github.com/bensyverson/workbench/commit/c9a42b10)
replaced with the trimmed Bench index that [scripts/gallery-index](../gallery-index/README.md) builds; the JS
sources are tagged `js-gallery-final`. What stays is the text-in, text-out logic and its stand-in, until the JS kit
is retired (job `r5jDw0`):

| File | Holds |
|---|---|
| `layout.js` | the import graph (`importGraph`, `staticImports`), the publish groups (`groupFiles`) and the entry and local pages (`entryPage`, `wrapped`). `kit/agent/test/prompt.test.js` imports `staticImports` from it |
| `fake-claude.js` | the local stand-in for an artifact's `window.claude`, a classic script for a browser; paste it before a served kit page to try the request box without a host. Tests read its source: `prerelease/fake-claude.prerelease.js` |

Tests: `prerelease/layout.prerelease.js` and `prerelease/fake-claude.prerelease.js` (the prerelease suite).
