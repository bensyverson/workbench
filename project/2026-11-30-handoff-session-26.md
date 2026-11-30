# Handoff: the core is built to hold a workbench, and panels are built up to the page

*2026-11-30, session 26 (main thread; every implementer and reviewer Sonnet, at Ben's word). Picks up after [session 25's handoff](2026-11-30-handoff-session-25.md). This session's commits are `c03ea40..` through this file's.*

## What landed

- [The core design](2026-11-30-core-design.md). Its decisions are the integrator's, none overruled yet: the Core holds the text and history; preview opens a second Core; tools meet only through facts; no permission system beyond a tool's declaration.
- **`kit/core/`** ([README](../kit/core/README.md)): one diagnostics list, and `createCore`, which holds what `main.js` held. The loader and the editor's model moved here.
- **`kit/panel/`** ([README](../kit/panel/README.md)): solver, text report, `--png` picture, pieces.
- **Panel views**: declared in a package, checked at load, and previewed by `wb preview`. The page does not draw them yet; it shows the part's text and one H015.
- Independent reviews of all three, each of which fixed real faults. The worst: inspecting a panel nested 30 deep ran out of memory, and `wb preview` exited 0 on a broken panel.

## Next

1. `xdspXW`: draw panels in the page at the solver's sizes. A slider with no `step` is judged as able to send any number in its range, so the page must not send what that check did not cover.
2. `QCrOS2`: blind legs (Sonnet and Haiku, one not a game) on the built language.
3. `CwSnJN`: move diagnostics out as a tool package, once 1 is done. Its spelling (a package with no Grammar, and how `.show` places it) is open and to be dogfooded: the design recommends `import <name>` and `<name>.view.<view>`.
4. `kzjN2Q` (a render view's checked drag) is still ready.

## Open, filed as issues

- `cJkPTc`, closed: Ben ruled after the handoff ("we can reserve `G`") and `G` is reserved. `scripts/stage2-probes/grammars.js` and some trial records use G codes and would now throw if rerun.
- Panels: `eN3ghu` (slow on thousands of different problems), `JkqEAl` (a press with no area), `uxRerK` (1 px bar), `VUCICO` (very deep trees; picture count), `cG7iEt` (`line: false`), `37r18W` (`--png` name collision), `7E5pJe` (API.md's `each`), `IthQ6o` (suspected doubled W009).
- Page: `FEyabd` (a refused Apply loses the draft), `kneUDq` (a load that throws stays on "loading…"; older than this session).

## Review

Everything kept this session was reviewed except the reviewers' own fixes (`d140597`, `1179a97`, `4df1c06`). **A departure:** the integrator did not read the whole diff of `9b3478b` (kit/panel) or `461ff34` (panel views) as delegation.md asks, to keep context; each had a fresh reviewer. Neither core review nor panel-view review ran a file upload or a failed test's Open in a browser.

## Suite

`npm run test:prerelease` 46 pass of 46, 150 s, at `4df1c06`. `npm test` 4,715, 0 fail (that commit's hook).
