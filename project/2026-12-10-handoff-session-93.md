# Handoff: session 93 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Open first: 61b66f19 breaks plots and traces (Ben to rule)

61b66f19 keeps a `.demand` Program's state across an edit, ruled by Ben on a cost estimate that was wrong. `guide/topics/plots.md` and `traps.md` teach `.demand` Programs that compute everything in `init` and rely on every edit running it again; those now keep stale values, slider drags included. `scripts/slow-probe`'s prerelease test fails for this reason (`examples/slow` computes in `init`; reproduced alone: shown 1, final 7 never arrives). Options put to Ben: revert (recommended; a picked file is lost on edit again, `LOhQVB` reopens), then design a way for a Program to say what survives an edit; or keep it and move every such Program's work into `step`, guide included.

Do not republish any page from main until this is settled.

## What landed

| Commit | What |
|---|---|
| 5cf03563 | an artifact with no store for the viewer keeps in the browser (`3ZXSi8`, leaf open) |
| dcff18c8 | a wire's record is delivered once after a rewind (`rSJfiP`) |
| 7699233b | map `max` enforced; host memory trap; core causes shown at the hook |
| 45d16226 | stale fields no longer block a persist write; lost writes said per Program |
| 1033da70 | `--engine c` (`ezkTAJ`, open for x86-64 and gcc parity) |
| 02531bef | a run's trap names its source line |
| 61b66f19 | `.demand` state kept across an edit: **see above** |
| dbe3266d | gesture values read alike on every engine outside a view |

## Qwen

Findings and brief lines: [qwen findings](2026-12-08-qwen-delegation-findings.md), "Session 93". Ben: no more controlled A/B runs; give Qwen real leaves and watch its transcripts. Its worst miss today: its overturn of the `.demand` record reported all tests green without the prerelease suite, which is what caught it, and I passed that on unchecked.

## Waiting on Ben

- The ruling above.
- `3ZXSi8`: after a republish, someone outside the org opens the public habit tracker.
- Rosetta (`softwareupdate --install-rosetta`) for `ezkTAJ`'s x86-64 parity.
- Wuffs: research says adopt 0.4.0-alpha.12 (stable 0.3 has no JPEG; no EXIF orientation).

## Next

`9y5JBK` (`--engine c` slower than wasm: about 30 pipe round trips a step) before stage 3's dogfood; stage 1's dogfood legs (not built); `qT2QV1`'s host pictures; `pp0rTG` (`Bytes == [u8]` crashes three engines).

## Prerelease

`npm run test:prerelease` on dbe3266d: **fails**, the one slow-probe test above; rust and doc pass. The commit hook's Rust tests ran 38 to 68 s against a 30 s budget, all with agents building; not re-timed on a quiet machine.
