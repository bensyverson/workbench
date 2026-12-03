# Handoff: session 38 (2026-12-03)

Start with `job orient`, then this doc. Current only if nothing is committed after the commit that adds this file. Ben asked for **Sonnet implementers and reviewers** this session.

## What landed (all on `main`, all reviewed)

- **Session 37's unreviewed work is reviewed.** Fixed: `wb run` kept a set param that an argument edit redeclared, and reported success; S129's and S119's suggested fixes changed or dropped what a wire says; the pins clock lost a space; two packages of one name looked alike in the Editor.
- **Package origins** ([draft](2026-12-03-package-edits-origin-reload-draft.md), stage 1, `iaw7uQ`): manifest `origin`, `scripts/pkg/vendor.js`, `scripts/pkg/notices.js`. Review fixed ten things; the worst, `vendor` writing into a non-empty folder through `link/..`.
- **Package files are editable in the page** (stage 2, `twwNv3`): Apply starts a new run, Undo and Redo move text and package versions together, a package downloads as a bundle. The in-page agent cannot edit packages. Review fixed a half-landed Apply during an open, and lost typing during a slow Apply.
- **`wb run` judges inputs in stamp order** on a session holding the earlier ones, installing argument edits as the page does.
- Trial checkers and scaffolds work with auto-wiring; `wb show` lists a keyed Control's keys.

## Prerelease and artifacts

`npm run test:prerelease` at `59dc920d`: 64 of 64 pass (69 s). Fast suite: 6,079 tests, about 24 s.

Republished from `59dc920d`: [gallery](https://claude.ai/artifact/Lu3sG2GkSNErB35zpQ1HZD) `1796341234-45f6`, [survey](https://claude.ai/artifact/QwfbA39PhfUMwaHmD6va6n) `1796341263-b33b`. Checked headless through `local-fake.html` only; **never opened on claude.ai** (`A9jSbi` stays open for that, and `FrA20O`'s playground criterion).

**The gallery build is at its cap:** 497 listed files, the test allows 500, the platform 511. Fix that before adding anything to the gallery.

## What needs Ben's eyes

| Question | Recommendation | Pick the other when |
|---|---|---|
| May the in-page agent edit package files? | not yet | the agent is the main way people change a workbench: then a per-package yes |
| Does a code edit restart the part, or keep its state? (stage 3) | restart | live tuning of a long simulation matters more than predictability |
| Rung 8, spectral path tracer: WebGL2 or WebGPU? | still open from session 37 | |

Browser, by hand: open the gallery, check dark mode, edit a package file and Apply it, drag something. Dev server: `http://localhost:8765/kit/page/host/?workbench=/examples/gallery/lens-bench/workbench.js` (check it is running).

## Open, in order

1. Stage 3, reload package code in place (`9fvyzh`). A custom element cannot be redefined in a page, so view-only swaps can cover only `render` and `panel` views unless element tags change.
2. `mlVMDJ`: a package edit is accepted only if the Program builds on it, so two broken packages cannot be fixed in the page. Needs a decision (apply several drafts as one step, or accept a version while the Program is unbuilt).
3. `4j56rI`: the gallery build makes a vendored, unmodified package read as modified.
4. Other issues filed this session: `Fh4vro`, `JB2icv`, `CUBVNP` (latent preset item only), `Nl8wou`, `mAcB26`, `EiqVIo`. `Zi0KLB` (Apply or Undo overwrites typing) is probably fixed by stage 2: verify, then close.
5. From earlier: `iv5Apm` items 3-7, `UiS8P9` (zip downloads), timeline stage 2, params in package tests.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Package edit applies as a new run (stage 2 before reload) | build reload directly | if losing the timeline on a code edit is unacceptable even briefly |
| Edited package versions stay in force for presets and new workbenches until the package is given again | revert on open | if opening should reset; edits would then be lost silently |
| Package manifest is read only in the page | rehash everything | if fixing several stale files in the page matters |
| `vendor` records the source folder's name only | a constant | if folder names can be private |
| `vendor.js --mine` removes one entry per run, so a second run erases an earlier hand's record | refuse a second run | if that is too easy to do by mistake |
| A package Apply during an open is refused | queue it behind the open | if people hit it |

## Traps and cautions

- `core.js` is about 520 lines, past the ceiling.
- Fourteen stale `.claude/worktrees` folders from earlier sessions remain.
