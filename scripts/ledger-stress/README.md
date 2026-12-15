# ledger-stress

A stress test of extraction and hallucination: a model builds Qwen-run ledger rows blind from handoff documents that carry planted traps, and a scorer checks the rows against a reference. Record and results: [the write-up](../../project/2026-12-15-extraction-stress-test.md).

| File | Is |
|---|---|
| `build.py` | Copies the slice's source documents into `docs/` (session 92, 99, 102 and 104), plants seven traps with an assert that each edit matches exactly once, and writes `reference.jsonl` from the real ledger. |
| `qwen-brief.md` | The task prompt a model gets; `<dir>` is the folder it works in. It does not hint at the traps. |
| `ANSWER-KEY.md` | The seven traps and their right answers. **Never put it where a blind run can read it.** |
| `reference.jsonl` | The 36 reference rows for the slice, trap edits applied. |
| `score.py` | Scores a rows file: fabricated rows, invented or wrong numbers, wrong outcome or thinking, invented leaf ids, quotes not found verbatim, traps caught or missed, and the shortfall file. |
| `test-rows.jsonl` | One of each failure, to prove the scorer flags it. |
| `results/` | The rows and shortfall files of the first three runs (Qwen, Sonnet, Haiku). |

## Run it

```sh
export LEDGER_STRESS_DIR=<a folder that holds no ANSWER-KEY.md>   # default: this folder
python3 -I scripts/ledger-stress/build.py                          # writes docs/ and reference.jsonl there
# give a model <dir>/docs and qwen-brief.md with <dir> filled in; it writes out-rows.jsonl and out-shortfall.txt
python3 -I scripts/ledger-stress/score.py <rows.jsonl> <shortfall.txt> <label>
```

`score.py` matches a row to a reference run by exact name, then by a shared commit hash or leaf id in the same session, then by text overlap of at least 0.25 (a guess, not calibrated). A row that matches nothing is "fabricated" unless its quotes are verbatim in the docs and share a word with its name or task; then it is listed as "unmatched but sourced: needs a human look".

## Traps

- **`build.py` fails or differs after the sources change** → it reads `project/`, the real ledger (`../localmodels/ledger/runs.jsonl`) and a memory file outside the repo (`~/.claude/projects/-Users-ben-git-workbench/memory/qwen-delegation-experiments.md`, which holds private notes: keep `docs/` out of git). That file grows, so docs differ from run to run. (confirmed 2026-12-15)
- **A scorer flag of "fabricated" or "missing" is not a verdict** → hand-check the row's quotes in the docs; a name mismatch caused five false flags before the id and text matching. (confirmed 2026-12-15)
