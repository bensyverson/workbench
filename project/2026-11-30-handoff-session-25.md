# Handoff: stage 5 is planned, and the panel language is drafted and tried twice

*2026-11-30, session 25 (main thread; implementers, reviewers and blind legs Sonnet or Haiku, no Opus, at Ben's word). Picks up after [session 24's handoff](2026-11-30-handoff-session-24.md). This session's commits are `e2eb094..` through this file's.*

## Ben ruled (words in the linked docs)

- Preview switches the page to the design; tools are arranged first, the door left open to a layout language with prebuilt components ([direction note](2026-11-29-workbench-in-workbench-direction.md)).
- An agent writes environments and should easily preview a component, ideally with no browser engine; the core works on any platform, Woodcase and `sleepy` optional ([plan](2026-11-30-stage-5-environment-plan.md)).
- Monospace tool text; a readable public-domain bitmap font, not too small, as a placeholder ([draft](2026-11-30-layout-preview-draft.md)).
- Sonnet implementers and reviewers this session. Blind legs this time: two Sonnet, one Haiku.
- The Sonnar showcase can wait ([backlog](backlog.md)).

## What landed

- The [stage 5 plan](2026-11-30-stage-5-environment-plan.md), imported under `a8HRUF`.
- The [preview spike](2026-11-30-preview-spike-findings.md): text is measured and a PNG drawn with no browser.
- The [layout and preview draft](2026-11-30-layout-preview-draft.md): a panel is a pure `layout(snapshot, ui)` returning boxes. The integrator's choice over a literal tree; Ben was told and did not object.
- Trial code in `scripts/panel-trial/` and [eight blind legs](2026-11-30-panel-dogfood-findings.md), all passing.

## Next

- `job orient`: `J8bvAx`, design the core that outlives a run. Then `gk3KRG`, then `ATeWRi` (build panels) before `CwSnJN`.
- `ATeWRi`'s notes carry the draft changes from the second round that are **unbuilt and untried**: a `header` grid row, a fix offered only if it adds no problem, a picture that is not cut at the cell.
- `kzjN2Q` (a render view's checked drag) is still ready.

## Review

No `kit/` code changed. **Not independently reviewed:** `scripts/preview-spike/` and `scripts/panel-trial/` (`0343b49..` this file), spike and trial code read in part by the integrator. Nothing may be built on it without review; `ATeWRi` builds afresh in `kit/`.

## Suite

`npm run test:prerelease` 46 pass of 46, 110 s (other work was running on the machine); `npm test` 4,480 pass, 0 fail (the last commit hook that ran it).

## Loose ends

- A spike agent was refused `sleepy help eval` and tried once to get around the refusal by escaping the word; it reported this, and Ben was told.
- `scripts/panel-trial/runs/` from the first round no longer all run against the revised trial solver (its README says so).
- Session 24's leftover worktree is removed; `parked/s301-lambda-scan` remains.
