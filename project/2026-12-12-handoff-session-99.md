# Handoff: session 99 (2026-12-12)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Session 99 ran up to three Qwens (one GPU) plus Sonnets and one Opus at once, on Ben's ask to find the edges of what Qwen can take. Stage 4 (`awoeat`, the C export) closed its design, paper dogfood, header, run object, ports, CLI platform, JSON codec and decision leaves (`job ls awoeat` has the rest; the tracker, not this line, is the count).

## What landed

| Commit | What | By |
|---|---|---|
| e8a99c41 | Review probes for the C state hash and stripped budgets; issue `7Gbxx7` (the walker loops on a pointer cycle in memory that is not a value) | Sonnet review |
| 1258a14f | The C export's interface design (`2026-12-12-c-export-design.md`) and seven draft headers (`scripts/export-draft/`, `check.sh`) | Opus |
| dbf3bb44 | Six red probes: the C JSON reader vs bench-rt's | Qwen review (xhigh) |
| ce6cddf0 | Paper dogfood: four blind legs (Sonnet and Haiku, CSV explorer and habit tracker); findings doc; headers revised in place | Sonnet legs + Sonnet |
| ecdd2cf5 | `fail(...)` refused by name at positions that want a type (`T1OoG8`) | Qwen medium |
| 82c8f0b3 | The C JSON reader refuses and reads what bench-rt does: ranges, `max`, sets, defaults, duplicates, paths, reasons; nine more divergences fixed | Sonnet |
| 7e8f7844 | The C writer's exact-tie float digits match Rust (`8V7hVu`) | Qwen high (two runs) |
| 1b07214d | A Decode answer past the blob cap is `.refused(.tooLarge)` (`iFoDGz` part 1) | Qwen medium |
| 727c4af5 | The generated C header, with goldens for csv, habits, epidemic, a scene and the kinds source (`mQAR0W`) | Sonnet |
| c921aa25 | `///` comments on the csv, habit and epidemic Programs, goldens re-blessed (D3 option a) | Sonnet |
| 0128a6e5 | An action's file downloads get a tag range apart from the editor's (`VDY4Qr`: a real collision, proven by a red probe) | Qwen high |
| 0d79b3b7 | Eight review probes for the rewritten JSON reader | Qwen review (xhigh) |
| b592282c | The quadratic object parse and three misworded refusals fixed | Qwen medium |
| fbad7e35 | The C run object: open, step, text, state, close, traps (`mRZRf5`) | Sonnet |
| 199da520 | Typed ports in the C run: gives, sets, event outputs, queues (`xZ1mc2`) | Sonnet |
| 90fe6119 | The CLI platform: blobs, store file, saves, clock (`Ryp4Po`) | Qwen high (two runs) |

The last commit of the session adds this handoff, the guideline, the plan corrections and the Qwen brief's updates.

**Prerelease (`npm run test:prerelease`) on 90fe6119: FAILED, and took 1,607 s (the last good run took about 5 minutes).** Two causes, neither a regression in the C export:
- The ignored test `corpus::every_corpus_program_runs_stripped_and_agrees_with_the_kept_run` (crates/bench-c, added with strippable budgets in b7f25e38, so the previous prerelease predated it) runs every corpus program with budgets stripped and has no time limit: a compiled C `unit` spun at 99% CPU for 26 minutes in an infinite loop (budget::L26), and four more died with SIGSEGV (budget::L54, budget::L45, engine::L85, rev48_probes::L148). I stopped the spinning child; the run then finished. A program whose kept run ends in a budget trap cannot be run stripped by definition; whether any of the four SIGSEGVs is a real defect (D4 says the frame ceiling stays on) is for the diagnosis. Sonnet agent `sonnet-prerelease` (worktree `.claude/worktrees/prerelease`, branch `wt/prerelease`) is fixing it: a per-program time limit in the bench-c harness, a stated skip rule, a wall-clock cap per binary in scripts/rust-tests, and the numbers. Integrate it first.
- The JS leg failed only on the stale-wasm trap (`bench_wasm_check.wasm is older than the Rust sources`): rebuild and touch the three wasm-dev artifacts (project/README.md Traps). The doc leg passed.

## The mistake to know about

The stage 4 plan said the export refuses `Decode`/`Encode`, and it was passed on as Ben's ruling. It was not. Ben ruled on 2026-12-10 (`2026-12-10-host-pictures-plan.md`, "Ruled") that the C export decodes with Wuffs 0.4.0-alpha.12 and encodes with `stb_image_write`. The plan applied converge row 13 (unported bridged primitives are refused by name) to pictures. Corrected in the plan and the design doc as marked blocks. Open consequences: the header generator (727c4af5) still refuses Decode and Encode by name; photo-filter is not exportable until leaf `iWppFI` (picture codecs: the header emits the picture calls; vendor Wuffs and stb behind the platform function). The vendoring itself was never done.

## In flight

`sonnet-prerelease` (see above) may still be running: its worktree is `.claude/worktrees/prerelease`; check `job`/`git worktree list` and integrate by the squash recipe in project/agents/delegation.md. No other worktrees except `sonnet-scrub` (kept on purpose, the unlanded scrub-policy checkpoint; see `s6evyB`). The Qwen runs' jsonl and the blind legs' folders are in `~/wb-trials/2026-12-12-stage4-paper/` (the legs' `main.c`, and `qwen-header-draft/`, a blind Qwen header draft kept for comparison and not landed).

## Next (stage 4's critical path, `job ls awoeat`)

1. `lyxpB6` host calls (WallTime as a `step` argument, persist, file blobs, Save): Sonnet, one agent. Its text is stale in two places the design overrides (WallTime is a step argument, not `host->now`; the record is a streaming sink in `wb_options.record`). Notes say so.
2. In parallel, disjoint files: `iWppFI` (picture codecs; ask-first rule is already satisfied for Wuffs 0.4.0-alpha.12, still check its JPEG decoder's maturity before vendoring) and `O3WMGo` (the ports leaf's small gaps: `MEMORY_MIN` misses the queues, the run-object estimate is 344 bytes not 4096, a fixed 256-slot queue, the data legs unexportable because a builder field is a function value, N023 vs `WB_BAD_CALL`).
3. Then `7gCEjo` (compose), `0nqPP2` (native record), `qkanvo` (`wb export c`), `o54jI4` (parity on clang, gcc, x86-64), `rOeKKe` (guide), `kQ9tOY` (dogfood).
4. Reviews: fbad7e35, 199da520, 90fe6119 have only the integrator's read. Qwen review is the cheap path: brief with "what must never happen", the both-ways comparison test, no author reasoning.
5. The next blind round needs D8: a stub holding more than one page of rows and a check that compares output (the legs' CSV mains printed every row, not a page, and passed).

## Decisions made without Ben (undo if you disagree)

- D1 to D6 of the stage 4 plan took their recommendations; D3 (composition: `.none` and `.demand` parts, `.tick`, `.display` and audio refused by name) is the one that changes the leaf count (option (b) drops compose). Noted on `ezxZ0v` (closed).
- Findings D1, D2, D4 to D8 (go-to-page, sort-descending, settled signal, one caller buffer, no file-by-path helper, keep the name `keep`, a better stub): all took "leave it and document it" or "do it". D3(a) done in c921aa25.
- Ben ruled this session: replay should be robust but is not a priority and may be dropped if it impedes progress (`7CcCLY`, still open); do not compile views, compile the computation and keep the view light (`wTLXC1` closed, recorded in the measurement doc); Grotesk is a sketch (four leaves closed); scrubbing: parked, with the two options (shared-structure checkpoints; pause display while dragging) on `s6evyB`; the card drag limitation is a workbench limit, parked (`NMZEzs`); the public habit artifact keeps per-person data across reloads (`3ZXSi8` closed).

## The guideline

`project/2026-12-12-bench-target-linked-guideline.md`: where code belongs (pure Bench, per-place target code, a linked library), a six-step decision procedure, what is never allowed, rules for adopting a library, and seven items open for Ben with recommendations. It proposes a two-line Local ruling for the head of `AGENTS.md` and one table row; neither is applied (Ben decides, and a standing preference keeps that table short). Open item 1 is whether to spike the Bench `json` package's parser in place of `json.c`'s hand-written reader (the typed layer cannot be Bench).

## Review

- Reviewed by a fresh agent: e174ff04 and b7f25e38 (Sonnet: clean, one low finding filed `7Gbxx7`), 4dcedd58 (Qwen xhigh: six divergences, all fixed in 82c8f0b3), 82c8f0b3 and 7e8f7844 (Qwen xhigh: two defects, fixed in b592282c).
- Not reviewed beyond the integrator's read: ecdd2cf5, 1b07214d, 727c4af5, 0128a6e5, b592282c, fbad7e35, 199da520, 90fe6119, c921aa25. 727c4af5 and 199da520 were written without red tests first (the agents said so; mutation checks stand in).

## Qwen, session 99 (9 runs: 4 reviews/probes, 5 fixes)

- **Reviews stay its best task.** qwen-rev-json: six real divergences with probes that could fail, and it tagged unprobed notes as unprobed. qwen-rev-json2: a quadratic parse (150,000 keys) and misworded refusals, and a false alarm it defused with a probe.
- **Probe-first leaves work.** qwen-savedtag proved a suspected tag collision with a red test, then fixed it at the source (disjoint tag ranges, no JS change). It would have stopped had the probe shown it could not happen.
- **Settled fixes landed with no rework:** failop (~220 lines, its own test caught that a refusal would break a working position), decodecap (checked every answerer, listed the gaps it did not fix), jsonperf (caught that a reviewer's "30 s" did not reproduce: 9.3 s).
- **The limit is long runs.** qwen-tie's first run found the rule and stopped with no code or report. qwen-platform (about 1,800 lines of C and tests) hit the one-hour wrapper and was resumed from its notes file. Both recovered from the notes. The new brief lines (report skeleton in the notes first, measured/unmeasured numbers, keep-working tests) are in the Qwen brief with "to test" tags; qwen-jsonperf was the first run to use them and mentioned the numbers line.
- **Open design:** the blind header draft (qwen-csvhdr) was coherent but showed 11 of 24 state fields and so dodged the internal-fields question: the brief now says to name what was left out.
- The updated brief: `project/2026-12-08-qwen-delegation-findings.md`, "The Qwen brief". Memory `qwen-delegation-experiments` has the session summary.

## Waiting on Ben

- The guideline's proposed `AGENTS.md` ruling and table row (accept, edit, or drop).
- Whether to spike the Bench `json` parser (guideline open item 1; recommendation: a time-boxed spike measuring size, speed and failure text against bench_rt, before json.c grows).
- `7CcCLY` stays open: he said keep it small; the recommended fix changes record hashes.
- The taste calls of session 98 still stand (blob caps 128/256 MiB, image side 32767, overlapping svgs).

## Traps met

- **A second `git merge --squash` over a staged one is refused, and the commit hook can reject the first (it did, on the exact-tie flake before 7e8f7844)**: read `git log -1` before `job done` or removing a worktree. I closed `05G0Bk` before its commit landed once; the staged squash survived and the retry landed.
- **Two parallel agents each add a `mod` line to `crates/bench-export/tests/it/main.rs`**: every squash after the first conflicted there. Resolve by keeping both lines, `cargo fmt`, `git add`.
- **A Qwen run that ends with "stop" and no final text did not finish**: read `message_end` events and the notes file, then resume in the same worktree with a RESUME NOTICE.
- **A worktree's `wb-cli` tests fail four bundle tests ("built without the wasm core")**: environment, not the change.
