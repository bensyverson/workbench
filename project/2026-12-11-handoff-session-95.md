# Handoff: session 95 (2026-12-11)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## What landed

| Commit | What |
|---|---|
| 754cdc4a | review of fc159b56: record drags reach the right target and part |
| 254a8dd1 | `keep` state fields survive an edit that reruns `init` (Ben ruled the marker) |
| 67c012d4, 5d29b510 | `examples/data-desk`; its layout holds still on a filter click (Ben saw the jump) |
| 4d99223c, d4aa11ed, 9e12b59f, f903cb0f | Qwen: gesture, headless, recovery, C engine and test-race bugs |
| f7ec66c0, eeea82fc | host `Decode` and `Encode` (PNG, JPEG), then its review's fixes |
| 049dc329, 55b9ebec | stage 1 findings, reaction-diffusion entry, `wb help limits` |
| 18268c7a | stage 3 dogfood findings and a headless guide-trial task; `BGtA3J` closed |

## Review

Reviewed by a fresh agent: fc159b56, 254a8dd1, f7ec66c0. The Qwen commits and eeea82fc got the integrator's diff read only. The data desk package (1,190 lines) was read once, not reviewed.

## Ben's rulings (end of session 95)

- Limits wording is fine for now, though probably too specific: loosen it when next editing the guide.
- Removed names in kept state: do what a person expects, without bending over backward for edge cases. Read as: a list or map drops only the dead entry; a single value takes `init`'s (filed).
- Compiled view code: Ben leans yes but wants data first: measure before building (`wTLXC1`).
- Offline audio render: yes (filed).
- Throwaway artifacts need not be public; don't raise publishing them.
- Waiting on Ben only: `3ZXSi8` (outside-org visit to the habit tracker), not on the critical path.

## Open

- `qT2QV1`: step 3 (rerun the photo legs on `Decode`) and step 4 (C export: Wuffs 0.4.0-alpha.12, which Ben accepted, plus `stb_image_write`). `fwu9UV` waits on step 3 for the image filter's gallery entry.
- `qxWfzS`: stage 3's recommendations (batch-work guide page first). Good Qwen or Sonnet work.
- `keep` has not been dogfooded: put it in the next combined blind batch.
- M1 testing is not routine (Ben): ask only for one expensive routine when it changes a decision.

## Delegating to Qwen (trial)

Ben wants it used more: ask at every dispatch what can go to it. Seven runs here, all landed or answered honestly; the integrator fixed one (a capture guard that a stale entry would have blocked). Up to three at once. In most runs it found a fault in the brief, usually a probe that could not fail or could not pass. **Run a probe red yourself, or say it is unrun, before naming it in a brief.** A person-reported UI symptom with no pane or click named cost a run: get those first.

## Next

`xwNNMQ` (job's next), `qT2QV1` steps 3 and 4, `qxWfzS`, `uFSS9p` (slow frame answers on a stage 1 page).

## Prerelease

`npm run test:prerelease` on f903cb0f: **passes** (js 164 s, rust 61 s, doc 13 s).
