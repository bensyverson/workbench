# Handoff: session 73 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

`wb run` is done and proved: the live dogfood's three blind legs (two Sonnet, one Haiku) caught all three planted defects with scripts that pass on the fixed workbenches (9 of 9; [findings](2026-12-08-wb-run-live-dogfood-findings.md)), and their friction is fixed. The in-page agent drives the same command set (`run(lines)`), `wb play --input` is retired, the book runs headless (`wb run --book`), and the release tooling is built with a fresh-shell install proof. **Next: review this session's commits, then the first release (Ben's yes), then an end-to-end trial from it.**

## What landed (56fefa31..HEAD), unreviewed by an independent reviewer

| Commit | What |
|---|---|
| aa19c1b6 | `wb run --book` (ddF8J6) |
| 52b818c1 | judge: three calls per leg, the median and spread (pIvkKc); the guide and check.sh use `wb run` (o6ByIY) |
| 051a0bc8 | a `send` button's click now plays (set_click played only sets: the page had the bug too); held pointers cancelled across a rebuild; the audio look window; one view spelling `<part>.<view>` (llw3rt, fHpOpW, UWngXD; audit of Fl5SWS, Qbg9Gf, uIN1DL, MkqxVX) |
| fedc2c70 | the run worker's frames in `SessionRun` (poT0Vw); a `.clock(.none)` workbench opens on its instant at 0 ([wb.instant-zero]: wb play was right, RlenCK); a record carries the package texts it rebuilt on (CkayRv) |
| 297eb8b7 | the agent's `run(lines)` verb, `--input` retired (Y8GmX9) |
| ade3b977 | release tooling: `build-all.sh` (4 targets, musl via rust-lld), pinned `install.sh`, gated `publish.sh`; `guide/SKILL.md` → `guide/SETUP.md` (Fork 2), `wb help setup` |
| a8f0ad32 | `wb run` addressing: `#<place>` paths, bounds hit testing, `label=` as drawn text (eqNPAX) |
| 54290f1f | live dogfood findings; Qwen via pi pre-authorized for E2E tests |
| 9c5d0ed6 | a refused `expect` is an assertion (no cascade); `above=`+`below=` a range; `wb help run-verbs` (6OJZNQ, Vapghi) |
| f2a40f93 | panels read as text; `names` lists only what a pointer down reaches, and `writes <path>` for a Control (w9yhPe, 6bFsHf) |

## Decisions made by the main thread (for Ben to check)

- **`label=` is what a person reads** (the drawn text, including a lifted letter), never the value a gesture writes: else a key wired to the wrong note hides behind its own label.
- **An input no element, Control or log reaches** is not driven by the agent's `run` either (as a person cannot drive it in the page).
- **A malformed `expect` fails without cascading** (WB026); bad grammar still exits 2 and cascades.
- **Release tags**: `v<V>` in bensyverson/wb, `wb-v<V>` here. `workbench.html` (the empty page) is the skeleton bundle with `wb-docs` emptied: not yet opened in a browser.
- **The click after a drag** stays a documented divergence (wb-core Traps): no Bench view reaches it.
- **"after N inputs"** counts a drag's previews now that `.clock(.none)` opens on an instant: filed under BI6Bzz, not changed.

## Next, in order

1. **Review 56fefa31..HEAD** (review.md; Sonnet reviewers by area: headless/wb run; frames + record; release scripts).
2. **The first release** (zP1KTH): needs **Ben's yes** and one run of the Linux binaries on Linux (or a CI ubuntu runner). Then `scripts/release-wb/publish.sh --stage <s> --assets <a> --publish` (README "Releasing"; dry run first).
3. **End-to-end trial from the release**: a fresh shell told "Make a <thing> using bensyverson/wb" (SETUP.md via curl, install.sh): Sonnet, Haiku, DeepSeek (OpenCode) and **Qwen via pi (pre-authorized, no ask; Ben's local server)**. Then the arm A rerun with the three-call judge.
4. **CDN loader** (7I6SDe): npm is logged in and the name is ruled, `@bensyverson/wb` (version = release VERSION); build it, then Ben's yes to publish.
5. Then: `Pwfq8T`, `Z6tc9c`, `ohaYF2`, the book's second half (`AdtNby`), `ypfWEI`, the page pass on the M1 (6y6R0U: send Ben an artifact URL), the gallery (Ben may trim it to 2 or 3 for v1), the JS kit's retirement (r5jDw0).

## Open

- **Hook timing**: `cargo test` 90 to 115 s per commit at load, against the 30 s budget.
- **Fresh worktrees have no wasm core** (126 npm and 2 bundle_core failures until built as the hook does): every agent hits it.
- **guide first read** is at 8,088 of its 8,100 gate: the next guide addition must trim.
- Live dogfood trial dir: `~/wb-trials/2026-12-08-live73/` (fixed and broken workbenches, the legs' scripts).

## Prerelease at wrap-up

`npm run test:prerelease` exit 0 (after f2a40f93): test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 (710 pass); Rust ignored tests 41 pass, 0 fail (the new all-examples `names` walk among them).
