# The kit page runs in a Claude artifact, and `sample` calls its tool

*2026-12-01, session 30. Probe 1 of [the thin slice plan](2026-12-01-thin-slice-plan.md). No bundler is needed.*

## Method

> **Note 2026-12-01 (leaf `TRGPN9`):** `scripts/slice-probe/` is removed, its questions answered here. [scripts/slice-artifact](../scripts/slice-artifact/README.md) builds the artifact with the request box in its place; the commands below run only at the commits that had the probe.

`node scripts/slice-probe/build.js <dir>` lays out the page and its sibling files (272 beside the page, 2.5 MB), published in two calls (254 files, then 18) as https://claude.ai/artifact/547sW6ST8Fd3cCPoigTVLD (private to Ben, capabilities `db`, `sample`). Ben opened it and pressed Ask Claude; the page wrote `probe/results`, read with `ArtifactData` (`get`, document version 9).

## Results

| Check | Result |
|---|---|
| The kit loads as sibling modules and runs `examples/survey` | `running`; no diagnostics, no errors, no content security policy refusals; `host.css` applied |
| Load time | 1.0 s the first time, 2.2 s on the reload (one reading each) |
| `db` | present; the page's report was saved |
| `sample.limits()` | `maxPromptBytes` 262144; tools up to 16; tiers `default`, `complex`, `quick`, `inherit` |
| One call at `quick` with a page tool | the tool ran with the right arguments; the answer was right; 2.7 s |

The prompt the page will send is 35 KB (`scripts/slice-trial/build.js`), well under the cap.

**Scope:** one viewer, one browser (Safari 27.2 on macOS, the owner). The run was reported paused at T 0 ("Click to start"); playing, input and the editor inside the artifact were not checked. Chromium, mobile and a shared viewer are untested.

## Seen

Ben did not see the Ask button where it first was, at the top of the page, though it renders there when served locally. Why is unknown. Pinned to the bottom left, he used it. **For the build:** put the request box where it cannot scroll away, and have Ben confirm where the top of the page is in the viewer.
