# The batch-work rerun, blind (2026-12-11)

Leaf `qxWfzS`. The stage 3 dogfood found the C engine unfindable and results with no documented way to a file. Since then: `wb bench run --out` (a4f6c78d), the C cache fallback, the batch-work guide page (d41c1899), and the slices shape. This reran the same two headless tasks with the `--engine c` / `WB_C_CACHE` / "time ir and wasm" sentence removed from `scripts/guide-trial/LEG-NOTE-headless.md`, so each leg had to find the engine, the cache and `--out` from the guide.

Run: `WB_TRIAL_DIR=~/wb-trials/2026-12-11-batch-rerun`, arm A, `setup.sh` then `run.sh` for `lens-sweep` (non-game) and `fm-render` (Bytes), each on `haiku` and `sonnet`, wb at HEAD 70720edb. Metrics from `scripts/guide-trial/tally.sh`.

| Leg | wall s | in | out | wb err/ok | difficulty |
|---|---|---|---|---|---|
| lens-sweep haiku | 417 | 2,757,001 | 67,501 | 3 / 10 | 2 |
| lens-sweep sonnet | 62 | 391,662 | 7,459 | 1 / 3 | 2 |
| fm-render haiku | 181 | 1,711,692 | 35,217 | 1 / 9 | 2 |
| fm-render sonnet | 53 | 360,386 | 4,917 | 0 / 4 | 2 |

## Verdict

The page works. All four legs opened `guide/topics/batch.md` from `start.md`'s row, chose `--engine c` unprompted, used `--out` instead of unwrapping JSON, and delivered a `run.sh` that reruns in under a second on the C engine (tree: 9 to 31 s; ir: 68 s on the lens sweep). Every leg byte-compared engines. Every leg hit the default step budget (exit 3) once or sized it up front; none was stuck.

## Friction (each is the leg's context, not a spec)

1. **The page checklist misroutes a batch task** (4 of 4). `places/shell.md`'s "Done when" demands a bundle and a preview. Changed: it now says "(no page: batch.md's)" and drops the redundant "the page is written". Not re-trialed; fold into the next combined run.
2. **No step count on success** (haiku, both tasks). batch.md says raise `--steps` by about 10 times past a small run, but nothing reports the steps a run used; Haiku bisected `--steps`. Parked: a `--stats` line or a count on success (a design question for `wb bench run`).
3. **No signed 16-bit byte setter** (haiku and sonnet, fm-render): `setU16le(v + 65536)` worked, and no doc says so. A WAV header recipe is also missing. Candidate: one line in `data-files.md` or batch.md.
4. **`wb bench run --help`'s example names a file that is not in the repo** (haiku).
5. **The C cache note prints on every run in a sandbox** (3 of 4). Harmless; sonnet set `WB_C_CACHE` to a local folder anyway.
6. Sonnet: `batch.md` says the C engine is "fastest on every long loop", but a 4096 x 32 ray sweep took 0.6 s on the tree engine; the page could say when it is worth it.
7. `audio.md` and `traps.md` read as page-only to an offline render (the legs skipped them).

## What this is not

Two Haiku and two Sonnet legs, one task pair; no DeepSeek or Qwen arm, no checker beyond `check.sh`. The legs' physics and audio were not checked by a person (fm-render haiku recomputed 224 samples in Python: exact; nobody listened). The narrowing and slices changes in the original gang were not exercised by these tasks.
