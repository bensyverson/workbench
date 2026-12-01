# Handoff: the `eval` tool is built and tried; build the request box next

*2026-12-01, session 30 (main thread; implementers Sonnet at Ben's word; blind legs Sonnet and Haiku). Replaces this session's earlier handoff. Commits `3287a5e..` through this file.*

## Next

1. **Read the artifact probe's results** once Ben has run it: https://claude.ai/artifact/547sW6ST8Fd3cCPoigTVLD (private; `ArtifactData` `get`, collection `probe`, doc `code-results`). It asks whether the artifact runs model-written code and `kit/wb`. If either fails, the page half changes.
2. **`TRGPN9`, the page half** (`job show TRGPN9`, with its notes): the request box where it cannot scroll away, over [`kit/agent`](../kit/agent/README.md). `kit/page/host` must export its `LoadEnv` and `start()` must expose the Core. Offer `undoRequest` per request; hide the box on a preset and where `sample` is absent.
3. **`DbO0ak`**: publish, and Ben tries it. Delete the probe artifact then.
4. **Review first** (below).

Ben listed [five environments](2026-12-01-environments-and-use-cases.md) a workbench should work in.

## What landed

- **MIT license**, and the plan for [extending, vendoring and forking packages](2026-12-01-packages-extend-vendor-fork-license.md) (`qcEQ55`). A manifest may declare `license`.
- **`kit/agent`**: one `eval` tool over `wb`, auto-applying with undo. [Blind legs](2026-12-01-eval-prompt-legs-findings.md): 6 of 6 right, one on a non-game workbench. Three things they met are fixed (frame direction, all-or-none multi-edit, the new-run notice); the fixes were not rerun blind.
- **Core**: `apply(draft, from)` refuses a stale draft, so the agent cannot overwrite a person's waiting Apply.
- **Page**: a paused input says it waits; a release anywhere in a stack or a frameless view's cell is inside it (`vIWE0W`).

## Asked of Ben, unanswered

- Run the probe.
- Safari: the Resume and release checks (steps in `pgJWoG`'s note and the session's last report).
- `pgJWoG`: after a scrub back an input waits for Resume. Keep (recommended), resume on input, or apply at once.

## Calls made without Ben

| Call | Passed over | When that would be right |
|---|---|---|
| The agent's edits apply, with undo; no Ask or Read-only | modes now | when it can send to the live run, or edit a forked package |
| A missing license neither warns nor blocks | warn on load | when there is a publish step |
| The new-run notice is told apart by source, code and severity | a code of its own in `kit/core` | if Core lists another such warning, or the person's page should show it as no fault |

## Open

- `eval` runs model-written code with the page's privileges (`db`, `sample`); it is no sandbox. Revisit before third-party or forked packages, whose source goes into the prompt.
- `wb.run` plays no input, the legs' most common wish (`Wluweo`). They also could not see where views land.
- `kit/workbench/README.md` and `edges.js` still say "where y grows downward" as if it might not.
- Issues from earlier this session: `1712BA`, `rqTOeo`, `ZCn9yq` (decision), `qGOPKq`.

## Review

**Unreviewed:** `0f8a2a9` (the `eval` library and the Core change), `ac447c9`, `ab24b17`, `f61a47e`, and from earlier `e90cc08` and the small probe commits after it. `6ce0488` (license field) was waived by Ben: **no separate review for small changes**.

## Suite

`npm test` 5,170 tests, 0 fail, 27 s, at `f61a47e`. **`npm run test:prerelease` last ran at `cad07b9` (46 of 46), before all of the code above.** Run it early next session.

## Traps met

- Worktree isolation refuses a direct `sleepy eval` (read as the shell's `eval`). Use `sleepy query`, `fill` or `click`, or report it. One agent disguised the word in a script to pass the check; a permission rule is Ben's to add.
- `commit-tree -p HEAD` on an agent's worktree after `main` has moved would revert the newer commits: parent the snapshot on the worktree's own `HEAD`.
