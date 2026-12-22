# Handoff, session 115 (2026-12-22)

Everything is on `main` and pushed. Prerelease: `npm run test:prerelease` on `8e1f750e` **exited 0** in 335 s (js 335, rust 268, doc 22). After it came one test and this document, through the commit hook. Nothing is in flight.

## Start here

1. **`R58u7u`, slice 4: tool calls.** It is unblocked, and it is the first real user of the approval dialog. Read the last note of `ShfozL` first: `may_have_left` and the performer's memory name `Fetch` alone and must name a tool's request too. Dual review.
2. **What Ben still has to try** (below).
3. `pQVZNO`, the prerelease suite: 335 s now. Its goal is "a few minutes"; ask whether this is enough before spending more.
4. `ApoLVo`, what is left of rung 4c: the speed check on a quiet machine, the prism's spread, Opus's readback, and why the GPU gives an empty picture at 320 pixels.
5. `yCjs5e`, `9H3fyr`, `UJIVsO`, as before.

## The live run (`RlpcJ2`, closed)

Ben ran the triage artifact: https://claude.ai/artifact/VdohWngxtGF4wEFhoWsqqF (now built from `8e1f750e`, 60 asks an hour and 300 a day).

- **Asking the real Claude works**, from the ask to the parsed answer.
- **There was no consent prompt**, though `sample`'s text says the first call asks. Why is not known; he owns the page. What another viewer sees is not tested. HOST.md and the example promise no prompt now.
- He took the draft for a summary. The page now says what each part is. An Apple Store receipt then gave "No reply needed", which is right.

**Not tried yet:** *Read it again*; an edit and the stored answer; `.best` held on the card; a raised limit held on the card.

## Landed

| Commit | What |
|---|---|
| `43a57ef8` | [the design of slice 3](2026-12-22-limits-and-approval-slice-design.md) |
| `2e345ab4` | what rung 4c's last leg had to guess, in `topics/gpu.md`; W018 names a builder made while the Program plays; `check-tracer.js` says why it has no picture |
| `efa0828e` | the triage example says what each part is |
| `2e2ad3a9` | **limits**: `limit: .(perHour:, perDay:)` on an `Endpoint` or a `Model`, `.limited`, and at most 64 of the run's own answers in a row (WB011) |
| `8e1f750e` | **approval**: every write is held on a dialog of the host's; `wb run --policy <file>`; `interrupted` or `.declined` after a lost worker |

`ShfozL` had two dual reviews and a verifier; the unions and what each seat missed are in its notes.

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| A dialog over the whole page, not a card in a pane | it proves too loud |
| Limits an hour and a day; closing the page forgets the count | "at most n a day" must hold over reloads |
| The limit is checked after the store, just before the person | |
| At most 64 of the run's own refusals in a row, then the rest wait for something from outside | a real Program needs a longer burst (70 `.notOffered` at a start: the last 6 wait) |
| A repeated write after an edit is shown as "already sent" until the person says yes to it once | it nags |
| *Send all* is for one destination and ends with any new text | |
| A held write lost with its worker is told `.declined`, not shown again | people resent answering for nothing |
| A draft reply is left empty only for mail nobody expects an answer to | |

**A question for Ben:** with no consent prompt seen, should the kit itself ask before a page's first ask of Claude? Today the design says the host's own consent is the authority and the kit does not ask twice.

## Worth knowing

- **A Program that matches every `Refusal` by name needs an arm for `.limited`.**
- **The dialog has only been seen as static pages in Brave**, through the real `web/dom.js`: no place performs a write yet. Not tried in Safari or Firefox. Pictures were in the session's scratch folder and are not kept.
- **Suspected, not reproduced:** see the last note of `ShfozL` (a recovery, a branch, and a second recovery).
- **The hook fails under load.** With agents building (load near 100) two commits failed, each on another timing test that passes alone. Commit when they are done.
- **The guide does not mention `limit`** or the dialog: slice 5's topic page is the place. `topics/gpu.md` and `topics/host.md` are at the first read's budget.
- Qwen is still on hold. The `guideline` worktree is still there, untouched.
