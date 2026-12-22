# numeric-trial: the paper dogfood of `space`, `march` and `chance`

Blind legs write a workbench against **draft** packages, so their names and argument order can change before the real ones are built ([the design](../../project/2026-12-21-numeric-toolkit-design.md); findings: [2026-12-21](../../project/2026-12-21-numeric-toolkit-paper-findings.md)). The drafts are not the shipped packages: they have no oracle and no review.

| Path | What |
|---|---|
| `packages/{space,march,chance}/` | the draft packages; a leg gets a copy and may not change it |
| `tasks/{tumble,cloth,dice}.md` | the requests: what a person wants, naming no function |
| `LEG-NOTE.md` | the paragraph after the request: the rules and the report's sections |
| `api.sh <package folder>` | the draft's signatures and docs, in place of `wb help package` |
| `probes/` | the two defects the findings measured in the drafts: RK4's order with a renormalizing combine function, and the hash's overlapping streams |
| `setup.sh <task> <model>` | a leg folder under `~/wb-trials/<date>-numeric/` (`wb/`, `bin/wb`, `packages/`) and its run folder, with the guide-trial sandbox |
| `run.sh <leg> <model>` | runs the leg (`claude -p`, haiku or sonnet) under a time limit |
| `check.sh <leg>` | the rules, PASS or FAIL, then NOTE lines: names imported from each draft and the math written by hand |

`setup.sh` and `run.sh` need the sandbox off. Tokens and `wb` calls: `node scripts/guide-trial/metrics.js <leg>.run/transcript.jsonl --json`.

## Traps

- **A leg is slow to check and run** → `setup.sh` copies `target/debug/wb` by default; set `WB_BIN` to a release build when there is one. (confirmed 2026-12-21)
- **The probes and drafts are refused with A078 once the kit has packages of those names** → run them with a `wb` built at 9cc31d7d. (confirmed 2026-12-21)
