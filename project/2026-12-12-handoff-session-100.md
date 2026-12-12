# Handoff: session 100 (2026-12-12)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Session 100 ran up to three Qwens (one GPU; four processes at the peak) plus up to three Sonnets at once, on Ben's ask to find the edges of what Qwen can take. **Stage 4 (`awoeat`, the C export) is built end to end**: `wb export c` writes a folder that builds with one printed `cc` line for a Program or a `.demand` workbench, with host calls, pictures, a native record, a measured `MEMORY_MIN`, and a parity bar over 28 targets. What is left of the stage is the dogfood (`kQ9tOY`), three small fixes and one decision for Ben.

## What landed (21 commits, `e94c3975..8e823aa3`)

| Commit | What | By |
|---|---|---|
| 1bae9fe5 | Picture codecs: header names Decode/Encode; Wuffs 0.4.0-alpha.12 and stb_image_write 1.19 vendored in `c/vendor/` (hashes, licenses in the README); slots in `wb.h` | Sonnet |
| c45c6771 | Host calls in the C run: WallTime step arg, persist, file blobs, Save, `wb_options.note` | Sonnet |
| f56fe6f3 | Data legs export: one rule for a builder field with no C form (header, descriptor, readers by name) | **Qwen high** (open design) |
| f640fbae | Decode/Encode performed through the slots; photo-filter runs end to end | Sonnet |
| 9663429f | `MEMORY_MIN` measured (init memory + run object + queues + a step); formulas for pictures and kept values in the header comment | Sonnet |
| 6816a3df | The composition schedule (`.demand` parts; survey `.tick` refused under D3(a)) | Sonnet |
| d6fadc17 | The native record: `wb_options.record` streams a `wb-run-record`; replays under `wb bench play --replay` on tree, wasm, c | Sonnet |
| c6f9ff99 | `wb export c` (library `bench-export/src/export.rs`, thin `wb-cli/src/export.rs`, `wb help export`) | Sonnet |
| d53cfab1 | Guide topic `native` (`wb help native`; not `export`, which is the verb's page) | Sonnet |
| f5990de2 | The parity harness (`tests/it/parity.rs`): the corpus through the folder, 7 flavors incl. x86-64 under Rosetta, mutation test, no-global grep and asm scan | Sonnet |
| 426ed3b0 / e1a40efe | CLI platform review (7 red probes) and its fixes (O_EXCL temp, name rule, case folding measured over the BMP) | **Qwen xhigh** / **Qwen high** |
| 428d0f39 | `wb run`'s store temp and input open no longer follow a planted symlink or block on a FIFO | Qwen medium |
| 228c80c0 | C platform reads a character device to the cap (my brief had wrongly said refuse every non-regular file) | Qwen medium |
| 0d72a8c5 | One C compile per build across tests (`compile_shared`), corpus sanitizers at -O0 | Qwen high |
| f4db3f1f | Hash walker refuses u32 wraps; the pointer-cycle hang is NOT fixed (needs a caller node budget, a signature change) | Qwen high |
| 7e04ba37 / 96a0a89d / 94b2e49e / 8e823aa3 | Reviews: C run + ports (clean, 6 probes), host calls (2 red probes), native record (13 green, 1 red), compose schedule (clean; wire order now checked; harness deadlock fixed) | Qwen high |
| f9677130 | Parity warnings: no-wire workbench and picture folder build strict; stb's four writable ints kept as a documented vendored exception | Qwen medium |

**Prerelease (`npm run test:prerelease`), run at the end on 1dab537d: ok.** js 141 s, doc 4 s, rust 175 s (the Rust leg first failed in 0.2 s, not in a test: `scripts/rust-tests/ignored.js` counts every `#[ignore` in a file, doc comments included, and three review files and parity.rs quoted the attribute in a comment; reworded in the commit after this one). The 100,000-instant chain run and the long hostile-file fuzz are in it.

## Open

- **`X5Bnsf` (in flight at handoff, qwen-hostfix, worktree `.claude/worktrees/qwen-hostfix`):** the host-call review's three divergences (outcome queue of 256 drops silently while wb-run answers every request; `accept: [""]`; the C Save `failed` wording lacks the quoted name). If its run ended, read `~/wb-trials/2026-12-12-session100/hostfix.jsonl` (`message_end` events) and the notes file, squash with the usual snapshot recipe, `cargo fmt`, commit. If it stopped with no report, resume in the same worktree with a RESUME NOTICE.
- **`j57RVM`:** a trapped run's native record has no final hash when the last good step was no checkpoint, so replay refuses it. Red probe `a_trapped_runs_record_replays_when_its_last_good_step_was_no_checkpoint`. Small, in `c/record.c`.
- **`kQ9tOY` (stage 4 dogfood) is unblocked** (`rOeKKe` stays open only for criterion `rRg`, the blind Haiku discovery leg, which belongs to this leaf). Blind legs run from the main thread (an agent cannot spawn agents): A Sonnet and B Haiku on the CSV explorer from the folder alone, C and D the habit tracker, E Haiku guide-only for discovery; `scripts/guide-trial`, `check.sh`, metrics per leg (tokens, wb calls, wall). Plan the harness first (a `.native` marker, `LEG-NOTE-native.md`, `tasks/csvx.md`, `habit-cli.md`). Note the C platform's `wb_cli.h` offers helpers (`wb_cli_now`, `wb_cli_time`), not `--now`/`--store` flags: the habit-cli task must say how the legs get a clock and a store. Criterion `Djs` (a native record loads in the page) is blocked by `h0Lwd8`.
- **`h0Lwd8` (decision, Ben):** the page core has no loader that takes a `wb-run-record` (checked: only `wb-commands/bench_play.rs` and `wb-run/log.rs` read one; `wb-wasm` has `live_record`, which writes). So "a native record replays in the page" is shown through the shared verb layer only. Does the page take a dropped record file? A product change.
- `7Gbxx7` (parked with a recorded reason), `O3WMGo` item 5 (name-kind membership), `7CcCLY`, `s6evyB` (scrub), the guideline's `AGENTS.md` ruling and the `json` parser spike (session 99's list): unchanged.
- **Test time:** `cargo test -p bench-export` is about 40 s under load (16.7 s quiet after 0d72a8c5, then the review and parity files added more). The hook warns above 30 s. Next trim: the slow files are `parity`, `host`, `memory`, `pictures`, `compose`.
- A flaky wall-clock probe (`rev_probes::an_object_of_many_keys_does_not_go_quadratic`) failed once under parallel load; rename it `timed_*` per the repo rule or give it slack.

## Decisions made without Ben (undo if you disagree)

- `WB_BAD_CALL` stays the answer for a step with an unset value input (the design doc and wb-run's README record it); `wb.h` now says so. Option passed over: `WB_TRAPPED` (no trap kind fits).
- Queue capacity stays 256 (`max` is a per-step delivery cap, not a backlog bound); the 256 drop is a defect (`X5Bnsf`).
- The composition's record is not built (a different format, `wb-workbench-record`); a record of a Program with Save, Decode or Encode is refused at open.
- Three dev-dependencies added to `bench-export` for tests (`png`, `zune-jpeg`, `jpeg-encoder` at wb-cli's versions, the picture oracle; `wb-ui`; `wb-workbench`; `wb-commands`): all workspace or already-pinned. The vendored Wuffs is now `include_bytes!`'d into the `wb` binary (3.7 MB).
- D3(a) holds: the survey is not exportable (`.tick` parts); criterion DH9's survey leg is therefore not met. If the survey matters as an export target, D3(c) (tick clocks) is the leaf to reopen.
- Un-park for the guideline's two-line ruling: unchanged from session 99 (Ben decides).

## Review

Reviewed by a fresh agent this session: 90fe6119 (CLI platform), fbad7e35 and 199da520, c45c6771 and f640fbae, d6fadc17, 6816a3df. Not reviewed beyond the integrator's read: 1bae9fe5 (the codec glue was held to wb's codecs and fuzzed, but no independent review), 9663429f, c6f9ff99, f5990de2, the fix commits (each was held by its own red probes).

## Qwen, session 100 (about 20 runs, counted by hand: reviews, fixes and resumes)

- **Open design worked, with a stop rule.** qwen-datalegs (`describe_builder` with function-valued fields) found the real first failure was the schema of the whole builder type, fixed a latent header-cache bug without being told, and STOPPED on the open WB_BAD_CALL/N023 question with four options. qwen-cycle wrote five cycle-detection approaches with costs, rejected the leaf's own option with a correct argument (a visit counter refuses valid shared values and cannot see a cycle through popped frames), stopped on the signature change, and landed an unrequested wrong-hash fix. The "list at least three ways first" line and the "stop if every correct way changes a signature" line worked.
- **A measurement brief beat a guess.** qwen-clifix was told a guessed Unicode table was unacceptable, measured Rust's `to_lowercase` over every BMP code point, and added a test holding C to it on 393k strings. qwen-testtime named what sat inside each timed span (12 ASan compiles = 27.6 s of 30.3) and mutation-checked every restructured test.
- **Qwen corrected my briefs and the docs, not only code:** `max` is not a queue bound; the page core has no record loader; `block_len`'s count does not wrap; refusing every non-regular file contradicts HOST.md (qwen-wbfifo kept streams, which exposed my clifix brief's error); an 18-minute "hang" was a pipe deadlock in the shared harness (qwen-rev-compose, after I killed the orphans).
- **Reviews stay the best task** (three real defects: outcome queue drop, empty accept entry, the trapped-run record) and two clean bills with probes that could fail.
- **The limit: a review run does not finish its report in an hour.** Four review runs (rev-run, rev-compose, rev-record at high/xhigh) hit the 1-hour wrapper with the report sections still "(fill at end)", despite the new "skeleton first" line (it wrote the skeleton, then never filled it). All resumed cleanly from the notes file in 25-40 minutes at medium thinking, with the first instruction "fill every report section before anything else". Next time: budget a review at two runs, brief "fill the report after every third probe", or run reviews at medium.
- **Concurrent edits across worktrees:** one resumed run wrote into another agent's worktree by absolute path (qwen-rev-run into qwen-testtime's `cc.rs`); the diff was clean, but read each squash diff for files outside the brief's list.
- **Reporting:** the brief lines mentioned in reports: skeleton first, forms that work today (each run kept a test for each), measured/unmeasured numbers (qwen-testtime and qwen-rev-cli re-derived a figure and said it did not reproduce), a refusal removed is a behavior change (qwen-wbfifo declined a refusal my brief asked for, citing HOST.md).
- Memory `qwen-delegation-experiments` has the session summary.

## Traps met

- **A pi launched with a trailing `&` sends no completion notification**: relaunch with the Bash tool's own `run_in_background` (I did, once).
- **`cargo fmt --check` passes in a Qwen's worktree, the hook still rejects a commit**: always run `cargo fmt` (not `--check`) in the main checkout before committing a squash; the briefs now say so.
- **A squash of an agent's tree conflicts in `README.md` and `tests/it/main.rs` (two `mod` lines) every time two agents add to the same list**: keep both sides.
- **The commit hook's `cargo test` ran 50 to 65 s** while other agents' suites ran; `npm test` and the Rust gate together are the slow part.
