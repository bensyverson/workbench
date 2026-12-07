# Handoff: session 61 (2026-12-07)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; the main thread (Opus) integrated and ruled. No Opus subagents.

**The page has a dock, the GPU draws in it, and Ben confirmed the live page's drag and undo in the published artifact.** The page core's boundary words landed at ABI 9 in one bump, with the GPU requests and `web/gpu.js`; wb-core holds several texts under one history with kit/core's diagnostics slots; the dock draws Lens Bench's panes as tiles; the `surface` node draws swirl on a real GPU, and `wb gpu` with `scripts/gpu-parity` holds the readback to the interpreter. Ben ruled three things (below), one of which makes every app view its own dock pane.

## Next

**Ben's priority (2026-12-07, after asking how close a functioning workbench is):** the upcoming page work before trying real use cases. Order: the reviews (item 1), then Mpo3N1 and P3xT81 (a comfortable clockless workbench), then the run that persists across edits (uE2G9V), the timeline (fecTEO), key routing (CjLTpG) and package files (GUsoRN) for workbenches that run over time and span files; the in-page agent (KaGZWY) after. GPU follow-ups fit in beside these where files don't collide.

1. **Review first** (review.md: each is over the line count or a fail-closed path): `1ee1c77f` (the dock, about 3,400 lines: model, draw, drag, storage, chrome_event routing, boot.js range routing, a dom.js ARIA-separator branch), `4d54315e` (wb gpu, bench-gpu compare, scripts/gpu-parity, view_call extracted from preview), `29f8a780` (release off the page, the editor core's key table; Ben tested it in the browser, the integrator read it).
2. **p8UBsO is closed** (Ben's file:// screenshot after this handoff was first written), which closed Apu7z9 and unblocks ZmcE7w's and 4Czla0's blocked leaves and 4jWnye. The artifact (https://claude.ai/artifact/W8Du6bgREgsBTf7DuTQ3jJ) predates the dock: republish it after the dock review.
3. **Mpo3N1** (each app view its own dock pane, arrangement per workbench): unblocked now that skHKS8 landed. The dock takes `set_panes(Vec<Pane { id, title, host }>)`, `use_key(...)` and a default layout from the caller (see crates/wb-core README and dock61's notes on the leaf); the key is today `page::DOCK_KEY`.
4. **P3xT81** (the panes: editor bar, Undo/Redo buttons, file picker, status line): its blockers V8AM34 and skHKS8 are done. Its note carries texts62's integration points, including moving `texts::Open`'s hand-written wire layout into wb-abi before web/ writes it.
5. **GPU follow-ups, in order of value:** `0k3lMH` (a slider that changes a literal's length recompiles the shader; preferred fix: a "param values only" rebuild that keeps the lowering and recomputes uniform words, then stable lambda names), `8xWEYJ` (a refused or failed shader says nothing in the page; ruled: its R codes join the live view's findings), `1AZsnS` (one unlowerable lambda refuses every surface in the file), `Y2ahBm` (the core grew 68 KB gzipped at 4d54315e with no page feature: attribute and cut), `LTzeRe` (VIEWS.md and the checker disagree with the built surface; Node == and Node ports admitted), `LdgEgN` (gpu.js robustness).
6. **Size:** 2,187,656 bytes gzipped (`crates/wb-wasm/SIZE`), 12 KB under Ben's 2.2 MB report point. Y2ahBm should win most of the 68 KB back; tell Ben when a landing passes 2.2 MB.

## Ben's rulings this session

- **A drag cancels only when released off the page**, not off the view (delivery decisions, 2026-12-07; revises the 2026-11-30 3OGUwJ ruling). Built in 29f8a780; Ben confirmed it.
- **Every view an app declares is its own dock pane**, with the arrangement saved per workbench and the workbench file's placement as its default (delivery decisions; the page core design's question 1 and 7 carry corrections). Ben: "I just don't think users would understand the difference." Leaf Mpo3N1.
- **The retiring JS kit's tests leave the commit hook** for `npm run test:kit`, which the prerelease suite runs (AGENTS.md). `npm test` is 675 tests in about 14 s.

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| `shader` in web/ allowed only as an exact WebGL2 member name (vocabulary.rs allowlist) | dropping `shader` from the ban; calling gl methods by string | if web/ ever needs the word outside the WebGL API |
| One agent built mPo7Dv and JGHsX5, so VERSION went 8 to 9 once | two agents and a rebase-and-renumber | — |
| Undo outside the editor through the editor core's KEYS table and chrome_event, not a boot.js stopgap | a document-level keydown in boot.js | — |
| The shade package has no `mix` (the core's covers floats and vectors) | mix, mix2 to mix4 in the package | — |
| Entry::text follows kit/core's listedDiagnostic (the fix on its own line) | the space-joined format texts62 wrote | — |
| A surface's GPU refusals become the live view's findings (8xWEYJ) | a page slot of their own | if the dock gains a per-pane problems strip |
| Step ids name a text (each keystroke of a merged run takes a fresh id) | one id per typing group | if the timeline leaf needs group identity |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `a3bf77f2` | shade62: the shade package (A7yGiA); vnoise/fbm CPU only until MrCyKn; Ben's drag ruling recorded |
| `98c77be9` | texts62: several texts, one history, step ids, diagnostics slots (V8AM34) |
| `4cbd1f00` | abi62: ABI 9 words, GPU requests, web/gpu.js, relay.js, key routing tables (mPo7Dv, JGHsX5) |
| `b38b8898` | rev61b: CRLF-model rewrite fix, composition left open by show, Entry text as kit/core |
| `272c39e6` | rev61a: one MORE loop, an unanswered download, a forged uniform count |
| `29f8a780` | release61: release off the page (Seen is the viewport), the editor core's undo/redo key table (syFrqf); artifact republished |
| `5dcf4ef5` | surf61: the surface node, swirl in fields-live, A032 relaxed for Node (mgp1Vd) |
| `d76f28f5` | rev61c: surface probes (red ones ignored for 1AZsnS, 8xWEYJ, LTzeRe) |
| `02ff9e4b` | the JS kit's tests moved to test:kit |
| `4d54315e` | parity61: wb gpu, bench_gpu::compare, scripts/gpu-parity (KgF57D) |
| `1ee1c77f` | dock61: the dock (skHKS8) |
| (this commit) | this handoff |

## Reviews and tests

- **Reviewed:** V8AM34 (rev61b), mPo7Dv and JGHsX5 (rev61a), mgp1Vd (rev61c), A7yGiA (integrator's full read; small). **Unreviewed:** skHKS8, KgF57D, syFrqf (Next, item 1).
- **Prerelease at wrap-up** (`npm run test:prerelease` on `1ee1c77f`, load about 6): passed. test:kit 5,270 tests (5,243 pass, 27 skipped, 0 fail); prerelease JS 709 of 709; every Rust binary's ignored tests ok (red_probe_ skipped).
- **Suite times:** Rust ran 31 to 54 s in the hook while agents built (load 6 to 12); the JS fast suite is about 14 s after the split. Neither measured quiet.
- **A V8 crash** (a fatal error with a stack dump) in kit/page/host/test/ask-panel.test.js failed one commit under load; it passed alone and on retry. That file is now in test:kit.

## In flight

Nothing. No worktree is left (dock61's, held by two hung `npm test` processes, was removed once they exited and the agent finished).

## Open

- **Filed this session:** `syFrqf`'s and the reviews' follow-ups above; `LdgEgN`, `LTzeRe`, `1AZsnS`, `8xWEYJ`, `0k3lMH`, `Y2ahBm`. Notes on `CjLTpG` (rev61a's key-routing points), `MrCyKn` and `R8nM9C` (vnoise/fbm need f32 ranges before the GPU dogfood), `P3xT81` (texts62's integration points), `4jWnye` (now the default arrangement of app panes).
- **From earlier sessions, unchanged:** see project/2026-12-07-handoff-session-60.md, "Open".
