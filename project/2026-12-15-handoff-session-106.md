# Handoff: session 106 (2026-12-15)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Stopped with nothing in flight; all worktrees of the session are removed (three locked-era ones remain: `agent-abe44c949b4db838b`, `guideline`, `sonnet-scrub`).

The session's aim (Ben): up to three Qwens at once plus as many Sonnets as there was parallel work, and probe Qwen's edges. The Qwen numbers are in `python3 /Users/ben/git/localmodels/scripts/pi-ledger.py report`; `pending` prints nothing.

## What landed (`1683e1ff..HEAD`)

| Commit | What | By |
|---|---|---|
| 8084b5bf | `wb bench check --target`; docs and the R011 refusal name the working command; the 476-step claim re-measured (475) | Qwen, medium, thick brief |
| e48fb7fc | Coil, a second `dmg` game (body in the tile map), bot, gate tests; leaf `2pebpB` | Qwen, high; first run died, resumed |
| 2d735041 | Picture caption gets room under the image (the cause was placement, not paint order); leaf `nCiOLT` | Sonnet |
| 12d20999 | DMG book, a screen-and-editor page, gallery entry, compare note; leaf `8xxAKF` | Sonnet |
| 3c43cc67 | The page warns (`WB010`, plus a warn row) when a delayed feedback loop never settles; also the DMG artifact URL in `gallery.json`; leaf `8iaEa9` | Qwen, high, thin brief |
| cc95f39e | Square and noise beeps in both games; `?audio-ring=<ms>` page setting; metronome example; `scripts/audio-lag`; leaf `byKkNJ` | Sonnet |
| 67ac3313 | The C test cache's key holds the compile-affecting environment (`CPATH`, `SDKROOT`, ...); a green two-host blob-cap test | Qwen review found it, main fixed |
| 5a8a5d98 | The 25 s scale-snap sim restored as a prerelease test; a wrong doc | Qwen, medium |
| 53c151fa | Old test scratch folders in `target/tmp` pruned; the gate's measured figures in AGENTS.md | Sonnet |

Also done without a commit: the blind Qwen extraction stress test (`DYr5XU`, closed); the DMG page published as its own artifact, https://claude.ai/artifact/XhgQk9zFm3qa2ZFsEHHXqS (declared `downloads` and `sample`, as the gallery recipe says).

## For Ben

- **Brave frame-rate check of `dmg` is still owed**, and the new page's audio in Safari: open `mole.html?audio-ring=40`, press A, read the underruns on the status line. Key to sound measured in Brave: about 175 ms default, about 45 ms at 40 ms, with underruns when the main thread stalls ([the design doc](2026-12-15-dmg-audio-design.md)).
- **A ruling on a workbench-declared audio ring** (leaf `8CiCeQ`): `bench/MODULES.md` says the ring is "never the package's"; the smallest design is `.audio(rate:, block:, ring: <ms>)`, a request the person's `?audio-ring` overrides. It needs a public API change in wb-run and wb-abi.
- **Every `dmg` game is now an audio program**: it waits for the first click, and `dmg:game` no longer exports to C or ESP32 (audio has no C form; added to the bench-export `REFUSED` list). If you want the games to export, audio needs a C form first.
- The gallery index (https://claude.ai/artifact/Lu3sG2GkSNErB35zpQ1HZD) was **not** republished: `scripts/gallery-index/build.js` refuses while `page-layout` and others have no artifact URL, which predates this session.

## Decisions made without Ben

- `8iaEa9`: kept the page's 1,000-instant cap (it bounds one interactive press; `wb play`'s 100,000 bounds a batch run); the loop is a warn row plus `WB010`, no new channel. A loop that needs one more instant than the cap warns.
- The `dmg` package's `ui` block got a `page` layout and a framed `screen` (the book leaf needed it; the brief forbade package edits and the agent reported the conflict). One book serves both games, so it names neither game's file (a link naming `mole.bench` is M002 under `snake.bench`).
- Coil's head and berry are sprites; only the body is tiles. busiest and dropped were already `expect`-able out values (the package's `budget` line); sprites-in-use is not, so Coil keeps its own `ink` var. That is the finding the leaf asked for; no package change.
- Audio: one part is enough (an audio clock of 800 samples at 48 kHz is exactly the game's frame). The workbench-declared ring was not built (stop rule).
- A Qwen review's confirmed defect was fixed by the main thread rather than by a Qwen run.

## Ready next

- `eGrJIG` (a text layer's `at` is in frame units but its font size is px: the cause behind `nCiOLT`; a design pass with a non-picture workbench as second reader), `8CiCeQ` (above), `dT2nAe` (three blob-cap observations, no defect), `g69ajT` (the gate is 36 to 37 s warm, floor about 27 s on 18 cores, bound by about 480 s of test CPU: wb-core's evaluation, bench-export's and wb-cli's sanitizer and C builds; a CPU cut needs a design call), `GUk2g2` and `DYr5XU` are closed.
- The DMG screen pane stays about 260 px tall at 1400x900 though its pane is 606 (the book leaf did not find why; in [the compare note](2026-12-15-dmg-book-compare.md)).
- `lowering_all.rs` does not walk the dogfood legs: still a ruling.

## Qwen, session 106 (the edges)

- **Thin brief, bar only, a design leaf (`8iaEa9`): the best result of the session.** It chose among options with reasons, measured the cap boundary on the right path and found six call sites where my brief said three.
- **New failure mode**: an open creative build ended on one 22k-token thinking turn that designed the whole game, with no tool call and no report (the "short steps" line did not stop it). The resume with "first action: write a 30-line design into the notes file" built the game at medium. Brief line for any open build: the design goes to the notes file first.
- Reviews with a "what must never happen" list and "write one differential test first": one clean (blob caps; it corrected my brief), one real defect (the cache key), verified by a fix applied in scratch. Add "clippy on test files" to review briefs (its kept probe tripped `type_complexity`).
- Extraction and hallucination stress test (a blind ledger backfill with seven planted traps): 33 rows, 0 invented numbers, 0 bad quotes, shortfalls reported for three sessions; it missed 8 of 36 runs that the docs describe without naming. The scorer's "fabricated" flags were name mismatches (hand-checked), not hallucinations. Kit: `/private/tmp/claude-501/s/353508958849/scratchpad/s-trap/` (scratch, may not survive).
- By thinking level in the ledger: medium passes 18 of 21 implement runs, high 8 of 18; high is for long open leaves and reviews.

## Traps met

- **`pi-ledger.py judge <short id>` matches the first of several rows** (runs started the same second share an 8-character prefix: "3 rows match") → pass the full run id.
- **A subagent's leaf can dissolve on contact**: `nCiOLT`'s premise (the image paints over the caption) was wrong; the agent stopped, I rescoped it, and the fix was in an example.
- **A parity-test refusal list must name a game that gains audio** (`dmg:game` in `crates/bench-export/tests/it/parity.rs`) → add it with the reason.

## Prerelease result

At `53c151fa`: rust ok in 290 s, doc ok in 35 s, **js failed on one test**: `scripts/host-conformance/prerelease/engines.prerelease.js`, "a page that never finishes is a timeout error" in chromium (the console line "error: stuck here" was missing from the message). It passed 8 of 8 when rerun alone, so it looks load-sensitive (a chromium console-capture race against its 3 s window); not investigated further.
