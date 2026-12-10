# host-dogfood

The blind paper dogfood of the draft `host` package ([host-draft](../host-draft/README.md), leaf `fiULHu`): four fresh legs, two Sonnet and two Haiku (never Opus), each write one Bench Program on paper against the draft and report. Nothing runs: `check.sh` checks a Program with the draft's own checker plus today's `wb bench check`, and the legs' reports are the data. Process: [project/dogfooding.md](../../project/dogfooding.md); layout and run pattern follow [control-to-dogfood](../control-to-dogfood/README.md).

What a leg meets: each capability found by use (a file a person gives, the clock, kept values, a save, a decode), the `.file` Control and its gestures, `Blob` and its reads, requests and their outcomes, `wb run`'s fixture verbs, and the alternative `host` block it must judge. Three of the four tasks are not games, and none names syntax, a host type or a rule.

| Task | Non-game | What it asks for |
|---|---|---|
| `csv` | yes | explore the person's own CSV file: table, sort, filter, per-column summary, a file larger than a view |
| `habit` | yes | habits, a check per day, streaks, today from the clock, kept between visits, noticing a new day |
| `photo` | yes | a picture in, three settings and a gray switch, the result shown, saved as a file |
| `chip8` | no (the game leg) | a CHIP-8 machine that loads a ROM, runs at its clock, draws 64x32, takes 16 keys |

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one per leg: the reading list (kit pages, then the draft; never `host-draft/reference/`) |
| `rules.md` | the rules, the work loop and the report's twelve sections |
| `tasks/<task>.md` | the four tasks |
| `setup.sh <task> <model>` | makes the empty `legs/<task>-<model>/` (a leg writes `<task>.bench` and `scratch-*.bench` there) |
| `check.sh <leg folder>` | runs `../host-draft/check.sh` on `<task>.bench`; prints `all passed` on exit 0 (scratch files are not checked) |
| `legs/<task>-<model>/` | each leg's file and `REPORT.md`; kept (committed) as the dogfood's data, as in control-to-dogfood; the folder does not exist until `setup.sh` makes it |

## Dispatch

1. `wb` needs to exist: `$WB`, else `target/release/wb` of the checkout (a worktree falls back to the main one's); `cargo build -p wb-cli --release` once.
2. `scripts/host-dogfood/setup.sh csv sonnet`, `habit haiku`, `photo sonnet`, `chip8 haiku`. The leg names are `csv-sonnet`, `habit-haiku`, `photo-sonnet`, `chip8-haiku`.
3. Start each agent (model as its name says; all four at once) with this pointer, with the leg and task filled in: "You are a blind leg of the host-draft dogfood. Open /Users/ben/git/workbench/scripts/host-dogfood/LEG-PROMPT.md, copy the fenced prompt with `<leg>` replaced by `<leg>` and `<task>` by `<task>`, and follow it exactly. Read nothing else in the repository that it does not list."
   - `csv-sonnet`: `<leg>` is `csv-sonnet`, `<task>` is `csv`.
   - `habit-haiku`: `habit-haiku`, `habit`.
   - `photo-sonnet`: `photo-sonnet`, `photo`.
   - `chip8-haiku`: `chip8-haiku`, `chip8`.
4. Save each final message as `legs/<leg>/REPORT.md`; record per leg the tokens in and out and the wall time (the leg cannot see them), and the leg's own count of check runs, errored and ok. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding.
5. To get a second model on a task (the draft wants at least one Haiku and one Sonnet overall), `setup.sh <task> <other model>`.

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a guess is friction in the draft's context, not a spec; diverge before converging. Count `GUESS:` and `STRAIN:` lines (`grep -c`) and read section 9 (the alternative) of each report. The size of the hand massage a Program needs to pass is itself a finding. Findings, with the changes to the draft, go in a dated doc under `project/`.

## What could tilt it

- **The reading list is long** (about a hundred kilobytes of kit pages before the draft): a Haiku leg may skim the draft. Read how much each leg says it read.
- **A passing check is weak**: it cannot see a request that never ends, a budget, or whether the task is done. Read the Program against the task by hand.
- **The `i64` and `u64` stand-ins hide width mixes** ([host-draft README](../host-draft/README.md), "What the stand-ins cannot catch"); a leg's types may pass here and fail when it is built.
- **The tasks name no capability**, so a leg that never uses `persist` or `Decode` for the task that needs it has missed it: say so in the findings.

## Traps

- **check.sh says "no wb found" in a worktree** → a worktree has no `target/`; it falls back to the main checkout's, else set `WB=<path to wb>`. (confirmed 2026-12-09)
- **check.sh prints HD10 "no file `header.bin` beside this one"** → the Program names a file it reads at check time that is not in the leg's folder; a leg's Program has no such file unless it uses `file <c>: Bytes` and the fixture is beside it. (confirmed 2026-12-09)
