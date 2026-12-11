# Handoff: session 94 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Open: what a `.demand` edit keeps (`LOhQVB`, Ben rules)

Ben had `61b66f19` reverted (`4cef06fb`): an edit runs `init` again, so a picked file is lost again. Next: options for how a Program says what survives an edit. It is a language-design question; bring options, don't pick.

## What landed

| Commit | What |
|---|---|
| fdd71b11 | `[u8] == Bytes` on every engine; a `Bytes` key hashes as its list |
| da27ce89 | `--engine c` batched: 0.51 s against wasm 0.63 s (FM, hash at end), 0.84 against 0.89 hashing every step. x86-64 parity passes; `ezkTAJ` closed |
| f6e92c0c | `--out` numbers a run's second save of a name; `pick` takes `\,` |
| 96254f6a | three stale host claims |
| 8f8f71c7 | Rust gate back under 30 s (22 to 28 s on a loaded machine; not re-timed idle) |
| 9c207ee1 | `.clamped()` compiles |
| fc159b56 | image in a framed view draws; record drags were never connected and now are |

The public habit tracker was republished from `4cef06fb`.

## Stage 1 dogfood (`fwu9UV`, open)

[Findings](2026-12-10-stage-1-dogfood-findings.md). Left: time the three pages (rebuilt on current main) on the M1 Air, replay the records across engines, a gallery entry, the limits text. Pages: `~/wb-trials/2026-12-10-reaction/` (rebuild with `wb bundle`; the shipped `page.html`s predate the fixes).

## Review

Reviewed: `4cef06fb` is a revert; `da27ce89` by a fresh agent. The other commits got the integrator's diff read only. `fc159b56` (about 330 lines of production code, new drag wiring) is the one worth a fresh reviewer.

## Waiting on Ben

- The `.demand` design above.
- `3ZXSi8`: someone outside the org opens the habit tracker, adds a habit, reloads.
- Wuffs 0.4.0-alpha.12 for image decoding (stable 0.3 has no JPEG).

## Next

`x9spNy` (stage 3 dogfood, unblocked); `fwu9UV`'s remainder; `qT2QV1`'s host pictures. Qwen took six runs: all landed, three needed the integrator (a second bug written into the spec, an unneeded delivery change, a case-folding miss), so read its reports against the diff.

## Prerelease

`npm run test:prerelease` on fc159b56: **passes** (js 98 s, rust 59 s, doc 12 s).
