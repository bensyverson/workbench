# outside-draft

The paper dogfood of stage 8a ([the design](../../project/2026-12-18-network-and-agent-workflows-design.md), sections 3 to 7): a draft of how a Bench Program calls outside itself (fetch, ask a model, invoke a tool, wake, approval, limits), written by blind legs before anything is built. Nothing here is performed by the kit. The findings: [2026-12-21](../../project/2026-12-21-stage-8a-paper-dogfood-findings.md). It is a sibling of [host-draft](../host-draft/README.md), not part of [guide-trial](../guide-trial/README.md), since a leg delivers no page.

## Files

| Path | What | Legs get it |
|---|---|---|
| `OUTSIDE.md` | the draft spec page: rule ids, placeholders only | yes, as `draft/` |
| `packages/outside/` | the draft's types as a local package (`use outside`), so a Program checks | yes |
| `ALT-OUTSIDE-TEXT.md`, `ALT-SEQUENTIAL.md` | the two drafts that are not contenders, for friction data | yes, read after the Program |
| `APPENDIX-INBOUND.md` | which names fit only a caller, for a later server | **no** |
| `rules.md`, `LEG-NOTE.md` | the leg's rules, report sections and prompt paragraph | yes |
| `tasks/<task>.md`, `tasks/<task>.files/` | the request, and the data the outside would answer with (`world/`) | yes |
| `check.js`, `check.test.js` | the leg's check (below) and its tests | `check.js`, as `./check.sh` |
| `setup.sh <task> <model>` | makes a leg folder under `~/wb-trials/` and its sandbox settings | no |
| `run.sh <leg> <task> <model>` | runs `claude -p` there under a time limit (haiku or sonnet) | no |

## The check

`node check.js <folder> [<task>]` runs `wb bench check` (dropping A072 between outcome cases, which the real host would lift), then the draft's rules `wb` cannot see: destinations and secrets only in top-level `let`s (R3), limits and tool effects stated (R4), no `Secret(…)` (R5), one output and one outcome input per request type (R6), a view (R7), the response file's shape (R8) and what the task needs (T). It does not run anything. `$WB` picks the binary.

```
node --test scripts/outside-draft/check.test.js
bash scripts/outside-draft/setup.sh <task> <model>
bash scripts/outside-draft/run.sh <leg folder> <task> <model>
node scripts/guide-trial/metrics.js <leg folder>.run/transcript.jsonl --json
```

## Traps

- **`check.js` on a folder in `legs/` fails R8 ("no file world/…")** → the copies leave out the task's data: copy the leg elsewhere, with `tasks/<task>.files` as its `world/` and `packages/` beside it. (confirmed 2026-12-21)
- **`wb bench play`, `preview` and `bundle` refuse a leg's Program** → two outcome unions share case names (A072), which only the built host lifts; read such a Program, do not run it. (confirmed 2026-12-21)
