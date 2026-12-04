# Handoff: session 39 (2026-12-03)

Start with `job orient`, then this doc. Current only if nothing is committed after the commit that adds this file. Ben asked for **Sonnet implementers and reviewers** this session.

## Next

1. **One or two more Bench conversions (Ben), then collect the DX feedback together and only then consider changes to Bench.** Don't fix the friction in [the findings](2026-12-03-bench-port-findings.md) first. Recommended targets, unread for feasibility: the FM synth's sample computation (per-sample state, speed) and Grotesk's outline construction (lists of lists, strings). Passed over: a runtime (stage 5 is unbuilt, so only its helpers could be tried). Use [scripts/bench-port](../scripts/bench-port/README.md) with a new task folder each. Two cautions for the next harness: declare signatures **faithful to the original** (this session's were pre-bent, so legs never hit those walls), and time the emitted JavaScript.
2. Review the unreviewed commits (below).

## Rulings (Ben, 2026-12-03)

- **No lasting JavaScript escape hatch**; UI JavaScript (custom element drawing) is an allowed exception, never the default, called out loudly; a renderer is computation and may not be JavaScript. In `AGENTS.md`'s local rulings; quoted in [the pressure test plan](2026-12-03-bench-port-pressure-test-plan.md). "Renderer" was read as code that computes a picture. Panels' `layout` and views' `render` are still JavaScript.
- Rung 8: WebGL2 for now. Agent edits to package files can wait.
- Ben approved the two-file `kit/page/host` patch an agent had been denied (in `43619c9a`).

## What landed (all on `main`)

- Zip fallback for refused downloads (`kit/zip`); the grip-drag judder fix (a view holds its geometry while a pointer is on it).
- Argument edits across build-time params: `wb run` writes the text as the page does; overrides that cannot be placed are dropped with N020.
- Package editing: K022 (element module reaching grammar, UI or runtime), element URLs kept across opens, "Apply all", drafts survive an open.
- `scripts/bench-port` and four blind legs; the optional-struct-key soundness fix (`fcfcb14a`).

## Reviews

Reviewed: `f3f3af10`, `8b996563`, `39225b28`, `43619c9a`, `5401a9ae`. **Not independently reviewed:** `fcfcb14a` (kit/lower and kit/ir: review first), `2961c47a` (judder), `b587fbce` (zip), `0b522378` (harness), and the small review fixes in `14c7cdb5` and `322d792a`.

## Tests and artifacts

`npm run test:prerelease` after `fcfcb14a`: 66 of 66 pass (77 s). The fast suite is about 6,240 tests, 28 s alone and 35 to 45 s beside agents (over its 30 s budget).

Republished (patch, 44 files each, listings compared with a build of `8b996563` first): [gallery](https://claude.ai/artifact/Lu3sG2GkSNErB35zpQ1HZD) `1796348865-7a4e` (491 files), [survey](https://claude.ai/artifact/QwfbA39PhfUMwaHmD6va6n) `1796348818-b7e5` (336). **Not opened after publishing, headless or on claude.ai.** Sharing unchanged (owner).

## Needs Ben's eyes

- Both artifacts load; in the gallery, Grotesk's Export `.glyphs` saves a `.zip` that unzips, and a second save is not rate limited (`UiS8P9` closes on this). Whether the file opens in Glyphs.app is unverified.
- The judder fix with a real mouse (Lens Bench, drag a diamond upward and pause).

## Open

- `7D8NGV`: the gallery build is at its 490-file test limit (platform 511): **the next new kit module fails the test.**
- Review findings: `RRM33h` (K022 bypass by re-export), `vYDMiX` (a Program Apply during an open is lost), `45JHYc` (Apply all and "under" drafts), `GRb4XQ` (lows, one needs a ruling). Probes: `2026-12-03-package-edit-probes.js.txt`.
- `QBJqP1` (preview keeps only the newest argument), `INkwXK` (duplicate helper name crashes), `r4dFdX` (optional key named like an Object member).
- `liDGLz` call out unlowered JavaScript loudly; `px0Cfx` rung 8; `9fvyzh` package editing stage 3 (reload in place), deferred behind the Bench work; `iv5Apm` items 3 to 7.
- Fourteen stale `.claude/worktrees` folders from earlier sessions remain.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Several drafts apply as one step | accept a version while the Program stays unbuilt | two broken packages should be fixable one at a time |
| An element module may not reach grammar, UI or runtime | re-register on each version | a real element needs its grammar |
| Refused downloads go in a zip | also offer `.txt` | opening without unzipping matters more |
| An argument edit on a shared text place is dropped unless the count is unchanged | compare the calls' other arguments | loops over changing items are common |
| A held view keeps its whole extent while pressed | keep scale and grow the box | live growth must show in custom elements |
| Bench test targets `lensbench` optics and `scene` | the virtual camera's small `lens` | if that was the lens meant |
