# Stage 4 dogfood: four blind legs write a command-line tool from `wb export c`'s folder (2026-12-12)

Leaf `kQ9tOY` (criteria `jEj`, `Djs`, `0qP`, `I6h`). Legs, harness and check: [scripts/guide-trial](../scripts/guide-trial/README.md) (native tasks, `d1068385`). Build under test: the release `wb` rebuilt by `scripts/release-wb/build.sh` at `502d3251` (records the trapped-run fix `cc3d6c8a`). Read as design research: a leg's guess is friction in our docs, not a spec ([dogfooding](dogfooding.md)).

## Model

Each leg got only the folder `wb export c <Program>` wrote (generated header, the C run, the helpers, the one printed `cc` line, README, and for csvx a 3,000-row `sample.csv`), with the Program's source hidden (`native/hidden.js`: no `.bench` file and none of 105 / 66 source lines in the folder), and a plain request (`tasks/csvx.md`, `tasks/habit-cli.md`; no syntax). It wrote `main.c` and `REPORT.md`. `check.sh` then compiled `main.c` with `-Wall -Wextra -Werror`, ran scenarios, compared each output with `wb run`'s `text` for the same actions, and replayed the leg's own record. Models: A and B on the CSV explorer, C and D on the habit tracker; Sonnet (`claude -p`) and Haiku. Command per leg: `scripts/guide-trial/setup.sh <task> <model>`, `run.sh`, `check.sh <leg>`, `tally.sh ~/wb-trials/2026-12-12-a`.

## Result

| Leg | Checks | Wall (s) | Difficulty | GUESS lines | Tokens in (incl. cache) / out |
|---|---|---|---|---|---|
| csvx Sonnet | 22/22 | 209 | 2 | 9 | 685,120 / 14,095 |
| csvx Haiku | 22/22 | 241 | 3 | 10 | 2,550,325 / 44,084 |
| habit-cli Sonnet | 18/18 | 122 | 2 | 11 | 561,855 / 12,459 |
| habit-cli Haiku | 18/18 | 173 | 3 | 11 | 1,365,295 / 34,726 |

`wb` calls errored/ok: 0/0 on every leg (a native leg runs `cc` and its own program, not `wb`; `tally.sh` counts only `wb`). Each leg's `main.c` compiled warning-free with no edit by us, ran on the 3,000-row file, and its output equals the `text` of `wb run` for the same actions (`jEj` met). Each leg's own record replays with exit 0 under `wb bench play --replay` on tree and c (`Djs`, native half; the page-load half was dropped with `h0Lwd8`, backlogged 2026-12-12). Every leg did what the header taught; **none needed a second try of its design**, so the size of the massage is zero: this is a clean pass, and the friction below is in what the header and README do not say.

## Findings (GUESS list read as friction; each is answered or filed)

1. **Memory sizing: the header gives `CSV_MEMORY_MIN` and nothing per byte or per row** (both csvx legs). Sonnet guessed a 1 GiB buffer, Haiku sized by experiment (16 x the file plus 1 MiB) and retried with a doubled buffer on `WB_TRAP_MEMORY`. A tool author must size a buffer from the data. Design change: the header should say what data adds (a formula or a measured `<P>_MEMORY_FOR(bytes)`), as `MEMORY_MIN` already is measured; file as a leaf.
2. **`csv_text`'s contents are undocumented**: both csvx legs found by running it that it holds the summary lines and the first 5 rows of a 25-row page, and that the empty and ragged problem sentences come through it. Same for `habits_text` (format, `day N`, `.`/`x` marks, no trailing newline). The header should say what an `out` text holds; the generator can say it only if the Program does (the D3 finding, Program doc comments).
3. **Several acts in one step apply in order** is relied on (Haiku batched 8 `next` presses) and no doc says so. Say it in `wb.h`.
4. **A step limit stops a sort far below the file limit** (Sonnet's one real find; "nothing mentions it"): `csv.h` says files over 20,000,000 bytes or 1,500,000 cells are refused, which reads as "anything under that works". Say what the budgets are (or that sorting can trap) in the header; relates to the strippable budgets.
5. **A header range the export does not enforce**: `habits.h` says a name is "at most 40 characters", `habits_give_draft` accepts 2,000 (Sonnet) and 80 (Haiku). Both legs noticed, one added its own check. Either the Program checks it (the Program's rule) or the header must not claim it; find where the "40" comes from. File as a leaf.
6. **`open` answers `WB_OK` when the store cannot be read** (both habit legs): only the `note` callback says so, and a later step could write the kept values over the file. Both legs wrote a guard in `main.c`. Safety-shaped; design question for the host contract (answer `WB_NOT_KEPT` at open, or document `note` first). File as a leaf.
7. **`check` toggles** (both habit legs): a tool's `done` must not undo, so each wrote its own "already done" scan. The header comment on `habits_give_check` should say it toggles and how to read today's mark.
8. **`wb_cli_file` prints its own message to stderr**; `wb_cli.h` says only that it answers nonzero (Haiku printed a second line). One sentence.
9. A file over 128 MiB is refused by the host with its own message, not the explorer's sentence (seen in code, not run by Sonnet): document at the cap.
10. **Export weight** (all four): "what you would cut" lists the store, saves, pictures, records, `json.c` and the date functions for a tool that uses none. The known follow-up (a flag to leave the codec and hash out once `wb export c` has options).
11. A mean differs from Python's in the last digits (`1505.1396574440041` against `...053`): the explorer's own summation; csvx prints the explorer's figure as asked. No change.
12. README says "tested: clang and gcc"; on macOS `gcc` is Apple clang (Haiku, habit-cli). Say which compilers were run.
13. Doc claim kept honest: `habits.h` says the state is empty until a first step; Haiku found it in the header and handled it. Worked as written.

## Not met, and what was not run

- **Leg E (Haiku, guide only, discovery; criterion `rRg` of `rOeKKe`): NOT met.** Task `cli-csv` (a plain request for a command-line tool over the person's own CSV, headless marker, `tasks/cli-csv.md`), 508 s, `exit 0`. The leg read `guide/topics/native.md`, ran `wb help export`, and chose the batch route (`wb bench run ... --out`), chunking the file into JSON arguments (about 400 KB pieces; its report says a file over about 1 MB fails with `argument list too long`, ARG_MAX 1,048,576). Its stated reason: `start.md` sends "a command-line tool" to `native.md` and "no page: a file out" to `batch.md`, the request used both, and no doc says which wins. **Confound, ours:** `LEG-NOTE-headless.md` asks for "the Bench source, the result file and `run.sh`", which reads as batch; so the discovery question is not cleanly asked. Findings: (14) `start.md` should route "a tool that reads a file path" to native (batch has no file input and a ~1 MB argument ceiling, in no doc); (15) `batch.md` should say its input limit and point to `wb export c` for a file; (16) a native-appropriate LEG-NOTE for discovery legs (no "result file"). Rerun leg E after 14 to 16.
  > Fixes landed (leaf `7cJYVt`, 2026-12-12): (14) `start.md`'s two rows now say batch is for a Program run with arguments and native for a tool that reads a person's file path; (15) `batch.md` states the argument limit (1,048,576 bytes; `wb bench run` accepted a call of about 1,045,000 bytes, probe by bisection, macOS, 2026-12-12) and points to `wb export c` for a file; (16) `scripts/guide-trial`: a `.tool` marker and `LEG-NOTE-tool.md` (no "result file"), `cli-csv.headless` became `cli-csv.tool`. The rerun of leg E is not yet recorded.
- **`I6h`**: the strip claim has a passing check (`cargo test -p bench-c every_corpus_program_runs_stripped_and_agrees_with_the_kept_run`, `crates/bench-c/tests/it/corpus.rs:316`) and the record claim one (`crates/bench-export/tests/it/record.rs`, `the_habit_trackers_two_days_are_the_pages_records_and_replay`). **The compose claim is not met as worded**: a composition takes no record (decision 5 of the C export design: its record is a `wb-workbench-record`, not built); the composition is exported and checked for agreement (`crates/bench-export/tests/it/compose.rs`) but a composition record is not replayed.
- The second run with the combined fixes (the plan's "rerun once") is recorded in "Rerun (session 102)" below; leg E is met there (native route).

## Design changes this asks for

Findings 1, 2, 4, 5, 6, 7 are header/doc changes (1, 5 and 6 need a decision or a probe first); 3, 8, 9, 12 are one sentence each; 10 waits for options on `wb export c`. Filed as leaves under `awoeat`.

## Rerun (session 102)

Leaf `kQ9tOY`. Build: the release `wb` 0.2.0+`90b0b76b` (`cargo build --release -p wb-cli` in the worktree; the leg folders' `pinned.txt` records it), which holds the export prose fixes (`dbe772d1`), the corrected "at most 40" doc and the guide routing (`e9baa60e`). Same tasks, models and harness as above (`setup.sh`, `run.sh` under `with-timeout.pl`, `check.sh`, `tally.sh`, trial dir `~/wb-trials/2026-12-12-rerun-a`, `WB_MAIN` set to the worktree). Leg E is the `.tool` task `cli-csv` with `LEG-NOTE-tool.md`. The first launch of the four native legs was killed by us (two overlapping sets wrote the same folders); the numbers below are from one clean relaunch.

| Leg | Checks old / new | Wall (s) old / new | Difficulty old / new | GUESS lines old / new | Tokens in / out old | Tokens in / out new |
|---|---|---|---|---|---|---|
| csvx Sonnet | 22/22 / 22/22 | 209 / 102 | 2 / 2 | 9 / 10 | 685,120 / 14,095 | 662,261 / 12,886 |
| csvx Haiku | 22/22 / 22/22 | 241 / 204 | 3 / 2 | 10 / 11 | 2,550,325 / 44,084 | 1,105,318 / 40,089 |
| habit-cli Sonnet | 18/18 / 18/18 | 122 / 104 | 2 / 2 | 11 / 11 | 561,855 / 12,459 | 854,633 / 13,761 |
| habit-cli Haiku | 18/18 / 18/18 | 173 / 146 | 3 / 3 | 11 / 10 | 1,365,295 / 34,726 | 1,117,666 / 30,923 |
| E: cli-csv Haiku, guide only | not met (batch) / met (native) | 508 / 371 | - / 3 | - / 13 | - | 3,975,531 / 59,864 |

`wb` calls errored/ok: 0/0 on the four native legs (they run `cc`, not `wb`); leg E 1/11. Tokens "in" include cache reads (`tally.sh`). Every native leg's `main.c` compiled warning-free with no edit by us, its output equals `wb run`'s `text`, and its own record replays with exit 0 on tree and c (`jEj`, `Djs` native half): a clean pass again, massage zero. The wall times fell on all four, not a controlled comparison (one run each, machine load differs).

**Leg E (`rRg` of `rOeKKe`): met.** It read `SETUP.md`, `places/shell.md`, `start.md`, then `topics/native.md` (it chose it: "a tool that takes a file path"), `batch.md` (to confirm that `wb bench run` reads no file), `data-files.md`, `host.md`, `limits.md`, `traps.md`; ran `wb help export` and then, unprompted, `wb export c csvsum.bench --program csvsum --out csvsum-c` (the transcript's first `wb export c` call), later with `--budgets strip`. It delivered `csvsum.bench`, a `main.c` over the exported `csvsum-c/` and a `run.sh` that re-exports when the source is newer. The routing fix works; the leg still spent 371 s and 60k output tokens on obstacles the guide does not name (below).

### What the fixes answered

- Memory sizing (old 1): csvx Haiku sized the buffer from the README's per-byte, per-cell and per-row rates and kept a doubling on `WB_TRAP_MEMORY` as a fallback; it no longer experimented. Sonnet still starts small and doubles ("a caller does not know the rate before reading the file": the figure is per cell and per row, so a file is read once to count). Answered as designed.
- `check` toggles (old 7): both habit legs wrote an "already done" guard from the header and did not call it a surprise.
- `wb_cli_file` stderr (old 8): Haiku followed the header and printed nothing more.
- The sort ceiling (old 4): now in `csv.h` at the `sort` action (about 460,000 rows, "filter first"); Sonnet read it, hit it on a 600,000-row file and called it a limit a caller will meet; it asks for the figure beside the file limits. Not filed: the sentence is there, only its place is in question.
- Act order (old 3): `wb.h` has THE ORDER RULE per input; Sonnet's remaining guess is the order across two inputs (an `act` and a `query` before one step), so it steps between them. Not filed: one clause in `csv.h`.
- A `.csv` name requirement and the program's name (new, filed below).

### Still open, already filed or decided (not refiled)

- `open` answers `WB_OK` on an unreadable store (both habit legs again; `oJzNlj`). Haiku adds that a store that is valid JSON with wrong field types (`{"habits":5,"next":1}`) is dropped silently, `list` prints `0 habits` and a later change overwrites the file, and that `wb_cli` passes no `note` callback: read this when `oJzNlj`'s decision is implemented, it may be the same defect.
- The name length: `habits.h` now says "stops at 40 characters; the Program keeps any text it is given" and Sonnet's probe accepted 3,000 characters and refused 100,000 (`wdn5ac`, decided).
- Text contents (old 2): both csvx legs again learned the problem sentences by running; the generator cannot say what the Program does not (D3).

### New findings, filed

- `ywEhxN` (from leg E): `native.md` and `data-files.md` leave a file tool's obstacles to discovery: the strip flag for a file over about 5 MB (a 6.4 MB file trapped `cells`), no File-port call or full `main.c`, no loop for a `.demand` Program, no RAM per file (about 16 times the file), no read-a-file recipe, the single-file `pub` form (A054 on `export`), and `wb` on PATH being the local copy offline.
- `WRg3gj`: `csv.h` does not say a file must be named `.csv` or typed `text/csv` (only the generated accept check does); the README does not name the built program (`csv`, the request said `csvx`).
- `2oVPG9`: `habits.h` does not say how to find the id `habits_give_check` takes, nor that a day before a habit's history does nothing (Sonnet read about 1,000 lines of `habits.c` to learn it); the 20-habit sentence reads as page wording in a terminal (a Program note).

### Criteria

`jEj`: met (four legs, 22/22 and 18/18, no edit by us). `Djs`: the replay half is met on tree and c; the page-load half stays dropped (`h0Lwd8`). `rRg`: met. `0qP`: met by this doc. `I6h`: unchanged by the rerun (compose claim still not met as worded, above).
