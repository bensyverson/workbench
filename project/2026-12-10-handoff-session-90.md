# Handoff: session 90 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Stage 2's host contract is closed, and its dogfood (`TLEmW5`) is unblocked.** Ben checked `persist` and `Save` in real artifacts. The `persist` check found that any `persist` Program showed no view or Controls panes in the page (*Run anyway* too): fixed in 15396865.

## What landed (01a4558c..this commit)

| Commit | What |
|---|---|
| 30d8cd21, 0e5dc53a | review fixes for `persist` and `Save` (rev90a, rev90b) |
| 15396865 | views of a run that starts after its first report |
| 35d6cf05 | `QKJrOP`, `AYg9NI` parts 2 and 3 (Qwen) |
| f797dd5c | `N8DEz9`, `yrNq1i`, `MLKTpS` (Qwen, narrowed on integration) |
| 0cb37bac | `98NoBb`, `lr0j1x` (Qwen) |
| this | rev90c's three fixes to the four above |

Everything through this commit is reviewed.

## Next, in order

1. **`TLEmW5`**, the stage 2 dogfood.
2. **Qwen run 4:** `cVHMi6` (time the page core's chunk lookup on a large heap, doc only), on a quiet machine.
3. New issues from this session: `tvisif`, `Q14T8X`, `e3B3nx`, `qPFO1c`, `PZwlJ9` (has a recommendation), `481KL9` (a design choice), `HwmCVF` (needs a number). Then `ezkTAJ`, stage 1's dogfood `fwu9UV`.

## Lessons

- **Every `persist` test passed while no `persist` page showed anything.** They asserted the store, never the panes. A hand check of a host feature should start from "is the page there", and a page test of a new start path should assert the editor takes its report.
- A first version of the red test passed before the fix, because it counted the held run's empty report.
- `sleepy shot --wait-for 'js:performance.now()>12000'` is how to screenshot a bundled page; without a wait it is blank.
- `npm run test:prerelease` fails on stale wasm test builds in a checkout where only some were rebuilt: the failure names the command.

## Qwen

Three runs, nine issues, all landed. One real over-reach (hover-only and drop-only children also blocked a picker), one wrong comment, one stale README line. It corrected the brief where the page could not in fact read a base64 Program, and added that. Its other pushback, not acted on: `u8`, `u16`, `i16`, `u32`, `f32` and enum named types still pass the checker and are refused at IR lowering, as bench-ir's README documents.

## Known and not filed

Compiled `show` of a deep self-holding value is still quadratic (each level seals its text and the parent copies it).

## Prerelease

`npm run test:prerelease` on this commit's tree: exit 0 (js 112.8 s, rust 59.9 s, doc 11.5 s), load average about 10.

## In flight

Nothing: no agent, worktree or claimed leaf is left. Three private check artifacts remain ("WB check: …"); delete them when no longer wanted.
