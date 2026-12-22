# Handoff, session 114 (2026-12-21 to 22)

Everything is on `main` and pushed. Prerelease: `npm run test:prerelease` on `3ccf8dfd` **exited 0** in 465 s (js 465, rust 327, doc 30). Nothing is in flight.

## Start here

1. **Ben's live run of `RlpcJ2`** (below). It is the first time a Bench Program asks the real Claude. If Ben has reported, record it, close the leaf, and fix what it found first.
2. **`ShfozL`, slice 3:** limits, approval of writes. Read its last note: after an edit, a Program that polls by POST is told "interrupted" as many times as it had posted.
3. **`pQVZNO`, the prerelease suite:** js sets the total now. Time it file by file in a whole run; the leaf's last note has the suspects.
4. **`ApoLVo`**, what is left of rung 4c: the speed check on a quiet machine, the prism's spread, Opus's readback, `check-tracer.js` reporting a timeout as "no surface", and the guide gaps the 90-minute leg named ([findings](2026-12-21-rung-4c-findings.md), last section).
5. `yCjs5e`, `9H3fyr`, `UJIVsO`, as before.

## The live run

The private artifact: https://claude.ai/artifact/VdohWngxtGF4wEFhoWsqqF (`examples/triage`, built from `3ccf8dfd`).

| Step | Expect |
|---|---|
| Open it | no prompt, no card |
| Paste a message, press *Sort it* | Claude's consent prompt (**record its words**), then a category, an urgency and a draft |
| *Sort again* | a new answer |
| Change a label in the Editor, sort the same message | the stored answer, quickly |
| Change `.balanced` to `.best` | the card names `host.model best`; nothing is asked before *Run anyway* |
| Decline the prompt, in a fresh sign-in | plain words saying so |

Nobody has looked at the page's layout: `wb preview --png` cannot draw this kind of view.

## Landed

- **An edit no longer repeats a write** (`66ddc9af`, `7sW4n5`), and the page's seam for a performer.
- **Asking a model** (`RlpcJ2`): headless (`30fff838`), then in an artifact (`f4c5a731`). [The design](2026-12-21-ask-a-model-slice-design.md). `f4c5a731` also closes a gap in `66ddc9af`: a state that starts over in place now counts as a restart.
- **A bundled page an artifact accepts** (`3ccf8dfd`): `web/model.js` held a U+FFFD, which the artifact host refuses.
- **The prerelease suite's Rust half**, 486 s to 327 s (`c42910f5`).
- **Rung 4c:** a Sonnet leg with a 90-minute limit finished in 26, 8 of 8 checks.

**Two commits have the wrong subject.** `10621718` and `acc752dc` hold only notes: their merges had failed unseen. The code is in `c42910f5` and `f4c5a731`. The trap is in [README.md](README.md).

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| After an edit, a write equal to an earlier one is "interrupted", once for each time it was made | a prompt is better (slice 3 can offer one) |
| Writes are matched by the request alone | two parts that send equal requests must not hold each other |
| Opening a file that is already running starts a new run | the run should go on |
| Tiers `.fast`, `.balanced`, `.best`; no naming of one model | a workbench must run on one model |
| The first press after an edit takes the stored answer (up to an hour old) | a repeated answer confuses people |
| A searching ask is never answered from the store | searches cost too much while editing |
| `wb run` answers a queue of any length at a script's end, up to 8 rounds or 20,000 new requests | a real script needs more |
| `wb gpu --no-reference`, a new public flag | the flag is not worth it; it can go alone |

## Worth knowing

- **The guide's host page is at its first-read budget.** The next line there needs a cut.
- **Not tested:** an answer that arrives after the message changed, in the triage example (headless answers within the command); two parts sending equal requests at once.
- **An edit while an ask is out** asks a second time and does not cancel the first.
- **Dual review:** in all three rounds, two Sonnet seats each, each seat found faults the other missed. The ledger is for Qwen runs, so the counts are in the notes of `7sW4n5` and `RlpcJ2`.
- Qwen is still on hold. The `guideline` worktree is still there, untouched.
