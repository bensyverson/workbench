# Stage 4 paper dogfood: what four blind legs guessed against the C export's headers (2026-12-12)

Leaf `05G0Bk` (`paper` in [the stage 4 leaves](2026-12-11-stage-4-leaves.md)). Four blind legs each wrote a `main.c` against a draft header alone ([the design](2026-12-12-c-export-design.md), headers in [`scripts/export-draft/`](../scripts/export-draft/README.md)); this doc reads what they guessed as design research (a guess is friction in our context, not a spec), ranks it, and says which header lines were revised. The design doc and the headers are revised in place; each revision is a block quote in the design doc naming its finding (F1 to F10 below).

**How the legs ran.** Each leg got `RULES.md`, a task (`csv-task.md`: `csvx <file.csv> [--sort <column name>] [--desc] [--page <n>]`, "a static buffer big enough for a 5 MB file"; `habits-task.md`: `habits [--store <file>] [--date <YYYY-MM-DD>] add|check|list`), `wb.h`, `wb_cli.h`, one Program header, the stubs and `check.sh`; never `reference/`. Code: `/Users/ben/wb-trials/2026-12-12-stage4-paper/<leg>/main.c`; the report of each leg (GUESSES, CALLS, could-not-do, would-rename) is condensed below.

**Metrics.** Source: the Agent tool's usage line for each leg (`total_tokens`, `tool_uses`, `duration_ms`; tokens are in plus out together, the tool gives no split; no flags, no `wb` calls: nothing here ran `wb`). The first-output call count (library calls from start to the first printed output, the reports' item 2) was kept for csv-sonnet only ("12-ish"); the other three reports' counts were not kept in the notes this doc was written from.

| Leg | Model | check.sh | Tokens | Tool calls | Wall |
|---|---|---|---|---|---|
| csv-sonnet | Sonnet | passed | 49,325 | 4 | 37 s |
| csv-haiku | Haiku | passed (also ran `--sort age --desc --page 2` on the stub) | 64,914 | 4 | 91 s |
| habits-sonnet | Sonnet | passed | 47,505 | 3 | 30 s |
| habits-haiku | Haiku | passed (also ran list, check and a bad date on the stub) | 63,839 | 7 | 76 s |

All four passed `check.sh`, and none of that says the program is right: **both csv mains print every matching row, not the page** (F1), and the stub's two rows could not show it. `check.sh` of a leg's folder compiles, links the stub and runs once; it asserts nothing about the output.

## What each leg guessed

The header line that misled, or the line that was missing, is in brackets.

**csv-sonnet**
- Buffer for 5 MB: 64 MiB. [`CSV_MEMORY_MIN` "what the Program holds once it runs needs more": no formula]
- Hands over the file with `wb_cli_file` and `csv_give_source`, found via `wb_cli.h`'s comment. [`csv_give_source`: "the host must hold blob" without saying how it comes to]
- Loading spans steps until `state.loading` is false. [no line says loading takes more than one step]
- `state.problem` is "" or a message. [`csv_State` has no comment on any field]
- `csv_Do_sort` sorts and `at` is a column; descending by pressing again until `sortCol`/`descending` read right. [`csv_give_act`: "`at` is 0 to 199"]
- Column indexes from `state.header`.
- No input goes to page n: `next` page-1 times. [`csv_Do` lists first/previous/next/last/clear only]
- `state.shown` is the rows of the current page, so it prints all of `shown`. WRONG: it is every matching row (F1). [`csv_list_int shown;`]
- `csv_text` needs no step of its own.

**csv-haiku**
- 64 MiB for a 5 MB file, written down as a guess; a cap of 1,000,000 load steps. [same as above]
- Loading ends when `state.loading` is false; `WB_IDLE` and `WB_NOT_KEPT` treated as non-failures. [`wb_status` does not say which function answers them]
- `at` of `csv_give_act` documented only "0 to 199"; `csv_Do_sort` and `csv_Do_column` overlap (the state has both `sortCol` and `filterCol`). [`csv_Do` has no comments]
- No input for descending or for a page: a second sort press reverses (right); `csv_Do_first` then `csv_Do_next` presses to reach a page.
- `next` at the end: unknown (it stays).
- `shown` undocumented, guessed 0-based row indexes into `rows` (right) but printed all of them (wrong, F1).
- `csv_text` ends with a newline or not: unknown (it checks and adds one).
- `csv_State`: which fields are public (`pending`, `pendingLine`, `quotes`, `blankLine`, `scanned`, `matches`, `shown`). [no comments]

**habits-sonnet**
- `--date` becomes `"<date>T12:00:00Z"` through `wb_cli_time`, fed to `habits_step`. [`wb_cli_time` is `--now`'s syntax; nothing says how `state.today` relates to a date or `epochMs`]
- A priming `habits_step` after `open`. [no line says the state needs a step]
- `draft` and `add` in one step. [silent]
- `check` by name needs a lookup: a linear search of `state.rows`; `day` unit versus `state.today` unclear. [`habits_give_check`: "`id` and `day` are 0 to 1000000"]
- Never calls `habits_give_keep` (unclear whether the step persists on its own; in fact `keep` cancels a removal and the step persists, F8). [`habits_give_keep`: "Keep. One a step."]
- `wb_cli_new(store, NULL)`: unclear whether NULL for `out` is allowed. (It is: the header says so.)
- A duplicate or empty name: trap or `WB_REFUSED`? Unknown. [`wb_status`]
- `wb_text`'s lifetime: spread over three places. `WB_IDLE` and `WB_BAD_CALL`: never said which function answers them.

**habits-haiku**
- `--date` built as `"<date>T12:00:00<zone>"` through `wb_cli_time` (no date helper; same as habits-sonnet).
- `habits_give_add` takes no name, so the name is the preceding `habits_give_draft`. [header never says]
- A habit id comes from `state.habits`; `day` unit versus `state.today` unknown. [as habits-sonnet]
- `WB_NOT_KEPT` reported when a store write fails. [guess; right]
- `*run` set when the buffer is too small? Unknown. [`habits_open`: "Sets *run, also when init traps"]
- When the store is written, relative to the step. [`habits_step` says "then writes the kept values", but not what a caller of `open` or a first step sees]

## Convergent findings, ranked by legs that hit them

Counts are of the four legs; tasks of two (csv, habits). No finding was hit by all four: the two Programs have different gaps, and two of the ten are about the shared `wb.h`.

| # | Finding | Legs | Wrong output? | Revision |
|---|---|---|---|---|
| F9 | `wb_status`: which function answers `WB_IDLE`, `WB_BAD_CALL`, `WB_NOT_KEPT`; refusal versus a Program's own answer | habits-sonnet, habits-haiku, csv-haiku (3) | no (csv-haiku handled `WB_IDLE` where it cannot occur) | `wb.h` statuses; design 6 |
| F1 | `shown`, `rows`, `matches`, `page`: what each holds | csv-sonnet, csv-haiku (2) | **yes, both print every row, not the page** | `csv.h` State; design 5 |
| F3 | When loading ends; that `filtering` follows it | csv-sonnet, csv-haiku (2) | latent: neither waits on `filtering`, which is wrong for a file of about 50,000 rows and up (the filter is a slice a step) | `csv.h` top, `csv_State`, `csv_step`; design 2 |
| F2 | What `at` means per `csv_Do`; sort cycles; no direction or page input | csv-sonnet, csv-haiku (2) | no (guesses right) | `csv.h` `csv_Do`, `csv_give_act`; design 4 |
| F4 | How much memory a file needs | csv-sonnet, csv-haiku (2) | no (64 MiB, ungrounded) | `csv.h` macros; design 10 |
| F5 | Which `csv_State` fields are the parser's own | csv-sonnet, csv-haiku (2) | no | `csv.h`, `habits.h` State; design 5 (the rule) |
| F6 | A date has no home: `wb_cli_time`'s `--now` text, and `today`/`day` units | habits-sonnet, habits-haiku (2) | no | `wb_cli_date`, `wb.h`, `habits.h`; design 3 |
| F7 | `give_add` takes the draft; what `give_check` takes (id from state, `day` is `today`'s count, a toggle, silent no-ops) | habits-sonnet, habits-haiku (2) | no | `habits.h`; design 4 |
| F8 | `keep` is not persistence; when the store is written; a priming step | habits-sonnet, habits-haiku (2) | latent: a leg skipping `keep` is right, but one calling it to "save" would cancel a removal | `habits.h` top, `give_keep`, `step`; design 2, 4 |
| F10 | One-leg contract gaps: `wb_text` lifetime in three places (habits-sonnet), `*run` on `WB_TOO_SMALL` (habits-haiku), `csv_text`'s newline (csv-haiku) | 1 each | no | `wb.h` top; design 7 |

The legs' guesses were mostly right: the failures are the ones where the right reading needed the Program (`shown`) or a unit (`day`). Where a guess was right, the header still was silent: csv-haiku's "a second press reverses" is the Program's cycle, and a Program that sorted descending first would have broken it.

## What the revisions are (header lines changed, in place)

Header files are under `scripts/export-draft/`; each revision's reason is in the design doc's block quote.

- **F1, F5** `csv.h` `csv_State`: every field has a comment; `shown` is "ALL matching rows ... not one page" with the page's slice; `rows` is file order, header row excluded; `matches`, `page`, `numeric`, `stats`, `filterCol` say what they hold; `source`, `line`, `pending`, `pendingLine`, `quotes`, `blankLine`, `scanned` are marked internal. `habits.h`: `Habit.first`, `words`, `carried` internal, `Row.done` says which days. Rule: every State field is exported, internals marked (design 5).
- **F2** `csv_Do`: a comment per member; `csv_give_act` and `csv_give_query` say limits, loss while loading, and the 200-character query.
- **F3** `csv.h` top comment (opening a file, "settled"), `csv_State.loading`/`filtering`, `csv_step` ("never WB_IDLE"), `csv_text` (its lines).
- **F4** `CSV_FILE_MAX_BYTES`, `CSV_MEMORY_FOR(bytes, cells)`, `CSV_MEMORY_FILE_MAX`; derived, not measured (design 10 says what `core` measures). `reference/csvx.c` takes `CSV_MEMORY_FILE_MAX` and presses sort until the state reads as asked (`--desc`).
- **F6** `wb_cli_date` (with stub and use main), the day formula in `wb.h`, "Days" in `habits.h`'s top comment.
- **F7, F8** `habits_give_draft/add/check/ask/remove/keep` say what the Program does; `habits_step` says its order (draft, add, check, ask, keep, remove), `WB_NOT_KEPT`, and the first step.
- **F9, F10** `wb.h`: who answers each status; `*run` NULL on `WB_TOO_SMALL` (all six stubs set it); "THE LIFETIME RULE" once, at the top.

## What the Qwen draft did differently

A separate blind Qwen4 draft of the same CSV header (`.claude/worktrees/csvhdr/scripts/export-draft-qwen/`: `DESIGN.md`, `csv_explorer.h`, `main.c`, `stub.c`) drew another interface; read as a second opinion, not a replacement:

- **The file goes in by path** (`bx_pick_source(run, path)`: the library reads it and registers the blob). Ours takes a `File` record and a `wb_Blob` the host holds, so the caller meets `wb_cli_file`, a blob and `csv_give_source`: three calls where Qwen has one. Neither Sonnet nor Haiku leg was stopped by it (both found `wb_cli_file`), but it is the one place our stranger sees a hash.
- **No state struct:** one accessor per State field (`bx_state_page`, `bx_state_header`) and whole-list views (`bx_strs`, `bx_ints` as pointer plus count), so a `[String]` is one call, not a handle, a count and an `_at` per item. Rows stay per item. Qwen drew only 11 of the state's 24 fields ("one of each shape"), so the question of F5 did not arise in its draft by omission, not by a rule; its DESIGN.md says "the generated header carries an accessor for every field" and so it would have faced it.
- **Memory:** a callback allocator pair in `bx_options` (default malloc), because "the explorer's state holds every row, so its footprint is unbounded". That removes F4 entirely (no size to guess). Ours chose one caller buffer for ESP32, no hidden allocation, bounded failure; our design passed the allocator over with a `grow` slot as the un-park (design 10, D5 below).
- **`init` is a separate call** (`bx_open` then `bx_init`); ours runs it in `open`. Qwen's order rule needs a `BX_ORDER` status; ours has none. No leg forgot an init, as there is none to forget.
- **Time:** `bx_step(run, t)` with the caller's seconds, refused if not advancing; ours has the run's clock and no `t`. Qwen noted the loading loop as its friction (two calls an instant) and proposed a platform `bx_step_idle`; our legs wrote the loop themselves, and a "settled" helper cannot be generic because settled is the Program's (`loading` and `filtering` here).
- **Errors:** `BX_RANGE` (out of range), `BX_QUEUE_FULL` (past `max` per step: send again), `BX_IO` (file unreadable), `BX_ORDER`, `BX_DISCARDED`; ours has `WB_REFUSED` for range, lets later steps take the rest of a queue, and has no I/O status because `wb_cli_file` answers it. Qwen's `BX_QUEUE_FULL` is a point for a caller who wants to know a give did not fit; ours hides it by waiting.
- **Name collision:** Qwen found by compiling that a type and a function cannot share a name (`bx_trap`); ours is `wb_trap` and `<p>_trap`, no clash, and the rename rule in design 9 does not name type-versus-function. A header-leaf test.
- **Limits it shares with ours:** `at`'s meaning, loading's end and the internal fields are unsettled there too (its header comments say "State.loading: the file is still being read", with no step count).

Taken: nothing copied. Passed on to `header`/`core`: the by-path convenience (D6), the type-versus-function collision test.

## Decisions for Ben (a missing input, or a taste call; the Programs are not changed here)

**D1. Go to page n.** The explorer has `first`, `previous`, `next`, `last`, `clear`; a tool that wants page 40 gives `next` 39 times (8 a step, so 5 steps). Both csv legs did exactly this and it works. Options: (a) leave it (recommended: the Program is the UI's, and the page count is small); (b) a `goto` member of `Do` using `at` (limited to 0 to 199, so pages past 199 are out of reach unless `at`'s range grows); (c) a port `page: [Page last 1]` with an int. Pick (b) or (c) when a non-button caller (a script, a test) must jump.

**D2. Sort descending in one give.** The Program cycles a column's presses: ascending, descending, file order. `--desc` is two presses; both csv legs and `csvx.c` do it by reading `sortCol`/`descending`. Options: (a) leave it (recommended, now documented); (b) `sortDown` in `Do`. Pick (b) if the cycle changes (a Program that sorted descending first would break the loop in `csvx.c`, which reads the state and so would still work).

**D3. Program doc comments, and whether Bench can mark a field internal.** Nearly every useful comment in the revised headers (what `shown` holds, what `at` means, what `keep` does) was written by hand from reading the Program: the generator can write only what the Program says, and `explorer.bench` has `//` comments on a few State fields and none on `shown`, `rows`, `Do` or `Act.at`; `habits.bench` has `///` on `Row` and none elsewhere. Options: (a) the header leaf writes each field's `///` (else `//`) comment, the Program authors add them where a stranger needs them (a `///` pass on the three founding Programs before the generator lands; **recommended**); (b) add a marker to Bench (`internal` on a field), which the export uses to hide the field's accessor while the state hash and the record still cover it: a language feature, and the rule in design 5 flips from "mark" to "hide"; (c) a naming rule (`_name` is internal): no language change but renames the fields. Recommended (a) now, (b) in the backlog until a second Program wants it.

**D4. A "settled" signal.** `loading` and `filtering` together say it; a caller must know both. Options: (a) leave it with the header's top comment (recommended; no legs got stuck on it once the comment says so); (b) a derived `busy: bool` field in the Program's State; (c) a generic `<p>_idle(run)` the exporter derives from the clock and the queues, true when a step with nothing given would change nothing (it cannot see a Program's own loop, so it would be false for one that loads on a tick). Pick (b) if more Programs load over steps.

**D5. Memory: caller's buffer or a grow slot.** The caller sizes a buffer; the derived macros say how much, and a stranger that guesses large wastes only address space. Qwen drew an allocator pair instead. Options: (a) keep the one caller buffer, with `CSV_MEMORY_FILE_MAX` (recommended; no leg trapped on memory, and the core leaf measures the real figure); (b) add a `grow` slot to `wb_options` (design 10's un-park) once a desktop caller reads a file nobody can bound. Pick (b) when a Program's input is unbounded (this Program caps itself at 20,000,000 bytes, so it is bounded).

**D6. The file by path.** Qwen's `pick_source(path)` has one call where ours has `wb_cli_file` and `csv_give_source`. Options: (a) keep the two calls (recommended: the Program names the port `source` and takes a `File`, and a host that is not a CLI has no path); (b) a `wb_cli`-level helper `wb_cli_give_file(cli, run_give, run, path)`, a convenience beside the platform, not the Program's header. Pick (b) if the first real users find the three steps heavy; it is source in `wb_cli`, so adding it later breaks nothing.

**D7. `keep` is a poor name for "cancel the removal".** The Program's name for the port is `Keep` (as in "keep this habit"); the exported function is `habits_give_keep`, which the legs read as persistence. The header now says what it does. Options: (a) leave and document (recommended; names are the Program's); (b) rename the Program's port and record to `cancel` (a Program change, outside this leaf); (c) an alias rule in the exporter (not recommended: two names). Pick (b) if a later leg reads it wrong again after the comment.

**D8. A stub that can show the wrong output.** The legs' stub had two rows and the check ran the program once with no assertion; the `shown` error passed `check.sh` in both csv legs. For the next round (the `header` leaf's golden header and the next blind legs), the stub should hold more than one page (more rows than `perPage`, 25) and the check should compare the output with a known page. Options: (a) do it (recommended); (b) leave and read each main by hand as here. Not a decision about the design, only about how the next round is run.

## What this does not settle

- Whether the revised headers now read clearly: no second round of legs ran. [dogfooding.md](dogfooding.md) says to gang changes into one combined run; this revision is that batch's input.
- The memory macros are derived from the layout, not measured (design 10, `core` leaf).
- Reference: `reference/csvx.c` was kept in step (`--desc`, `CSV_MEMORY_FILE_MAX`) and was shown to no leg.
- `check.sh` exits 0 on the revised drafts (7 headers and `csvx.c`); it checks that every function is called and that the headers compile twice, not that a comment is true. The comments of `csv.h` and `habits.h` were written from reading `examples/csv-explorer/packages/explorer/explorer.bench` and `examples/habit-tracker/packages/habits/habits.bench` (2026-12-12), not from a run.
