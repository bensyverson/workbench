# Qwen4 as a delegate: findings (session 76, 2026-12-08)

Ben asked to try Sonnet-level leaves on Qwen4 35B-A3B through `pi`, reviewed carefully, to build an instinct for which tasks it can take. This doc keeps one row per run, and the lessons drawn from them.

**How a run goes.** There is a hand-made worktree (`git worktree add .claude/worktrees/<name> -b wt/<name> main`) with `node_modules` linked. The brief stands on its own: pi cannot reach `job`, so the integrator claims and closes the leaf.

> **Correction (session 78, 2026-12-09):** that was wrong, an assumption never tested. pi runs `job` like any shell command: a run asked for `job --db /Users/ben/git/workbench/.jobs.db show gO9SUj | head -3` printed the leaf. The refusal that inspired it is Claude Code's worktree isolation, which pi does not have. A Qwen run claims, notes and releases with `--as <name>` and the absolute `--db`, as any subagent does; it still never runs `job done`. The run is `pi -p --provider splash --model qwen4-35b-a3b --mode json "<brief>"` from the worktree, and its JSON events go to the scratchpad. The integrator snapshots and squashes it like any agent's branch, and checks the work independently (its own grep, its own read of the diff), not from the report. The token figures are pi's `usage.input` and `usage.output` summed over the assistant messages in the JSON events (a short Python read of the run's `.jsonl`).

**Driving it (changed after run 1).** The second and third runs were started the same way, as background `pi -p` calls, and both sat idle: about 0.3 s of CPU, no JSON event at all, one for 18 minutes. **Cause, confirmed:** `pi -p` reads stdin until it closes before it starts. Neither stalled run left a session file under `~/.pi/agent/sessions/`, so pi had never begun. Two runs with the same tiny prompt showed it. Fed from `(sleep 25) |`, pi answered after 26 s. Given `< /dev/null`, it answered after 2 s. A background shell can hand pi an open stdin that never closes. **Always pass `< /dev/null` to `pi -p`.** Ben's call (2026-12-08): a Haiku agent drives each run instead. It starts pi interactive in tmux, watches the pane, answers any prompt within the brief's rules, nudges it when it is stuck, and saves its report and the session file for the metrics.

## Runs

| Leaf | Kind | Wall | Tools (errored) | Tokens in / out | Verdict |
|---|---|---|---|---|---|
| `5Gy1eI` | Deletion with a reference sweep: three JS-era tools and every live pointer to them | 574 s | 49 (2) | 41k / 20k | **Good.** Landed as bc09afa6 with two integrator touches |
| `eZ4NCZ` | Rust behavior change across three crates under a ruling, with a red probe to turn green | 520 s | 80 (5) | 57k / 27k | **Very good.** Landed with one integrator edit, to its commit message |
| `6cpPeW` | Runtime-state change in the page core's live paths (count a person's inputs apart from T) | 1,350 s | 123 (2) | 126k / 86k | **Works, not landed.** Gate green; its design (a side record of preview log indexes) needs a review first. Kept on branch `qwen76b-result` |
| `Pwfq8T` (session 77) | Rust change across three crates under a settled design, with a red probe to flip and an open question (does a wire stale the same way?) | 1,476 s | 170 (5) | 146k / 61k | **Very good.** Right fix on the named path; answered the open question with a probe; found and reported a gap the brief missed (DrawnOn ignores params) rather than patching around it. A Sonnet agent closes that gap before it lands |
| `mXysUC` (session 77) | Measurement and a findings doc, no product code | 1,368 s | 151 (5) | 71k / 70k | **Very good.** Traced, counted with a temporary patch (reverted), ran interleaved A/B rounds against a calibrated harness, wrote a doc with commands per figure; verdict "not worth fixing". Spot checks agree. Caught a stale tool README |
| `QpJwwF` (session 77) | Page JS and Rust headless kept in step: a geometry fix across web/dom.js, the page core's layer styling and headless hit testing | 1,267 s | 122 (1) | 108k / 80k | **Very good.** Reused the one fit implementation on each side instead of a third copy; found that the brief's starting probe geometry cannot go red on this bug (a square box re-centers onto the right rectangle) and chose one that does; three red-first test sets (headless, the page's marks, the JS fit). Landed with no integrator edits |
| `nvmGdo` (session 77) | Fail-closed package check: refuse a duplicated path (new K code), show K004 without refusing, from a verifier's red probes | 1,047 s | 90 (1) | 57k / 33k | **Very good.** Took the next free code after reading the reserved list, put the duplicate check where a list (not a map) can see it, confirmed the CLI readers cannot meet duplicates and said why; stepped outside the brief's file scope twice, each time with the reason verified (the Diagnostics slot lives in session.rs; the code registry needs a help line) |
| `KEZvUr` (session 77) | Download's manifest rewrite under a ruling, from a reviewer's red probe | 835 s | 78 (2) | 52k / 29k | **Good.** Right fix; replaced the probe's old "reopens clean" assertion, which contradicted the ruling, and said why. Weak: added a third manifest-rewrite function (`hashed_manifest_all_missing_kept`) beside two that nearly match, where folding the rule into the existing one would have kept the API smaller |
| `gO9SUj` part 1 (session 78, qwen78a) | Six JS-era Controls and panel defects probed against the Rust page, fix where a rule settles it | ~34 min | 185 (4) | 155k / 81k | **Very good.** Five do not recur (regression tests), two real ones left as named red probes with the design gap stated; caught two premises of the brief that later rulings had settled (`[grip.clamp]`, vector Controls declare no range). Test-only |
| `h3qCQx` part 1 (session 78, qwen78b) | Six JS-era draft-loss and stall cases probed against the Rust editor core | ~24 min | 91 (0) | 106k / 46k | **Very good.** Four do not recur, two real ones left as red probes with options; found that the page's JS shows no refusal code to the person. Test-only |
| `h3qCQx` rulings (session 78, qwen78c, two runs) | Two rulings built: Apply all refuses a moved base; a refused edit is listed in Diagnostics | ~33 + ~6 min | 97 (0) + 40 (1) | 98k / 57k + 47k / 35k | **Good.** Built both as ruled and reused `Commit.base_hash`; reported that `apply_drafts` had no product caller only after hardening it. Round 2 retired it and moved its tests to the live path. Weak: did not check callers before changing an API |
| `SStwjC` (session 78, qwen78d) | New checker error (A091) across crates under a ruling | ~37 min | 118 (2) | 81k / 42k | **Very good.** Proved the checker's set equals the run's by construction, took the next free code, fixed the two fixtures the ruling broke and said why. Weak: let A091 fire beside A003 for a pair in one file instead of asking (integrator fixed). A reviewer found nothing serious |
| `gO9SUj` part 2 (session 78, qwen78e) | Five JS-era render-check (W009) cases probed against wb-ui | ~30 min | 77 (4) | 68k / 53k | **Very good.** Two real false refusals fixed red first (disabled inputs, inputs inert under `<svg>`), three shown not to recur or not expressible in Bench, each with evidence; corrected its own probe when the red showed the check's real contract; reported a possible false pass outside its cases |

### `5Gy1eI`: delete the JS-era gallery readers

- **Right:** it deleted the right files, kept the two `slice-artifact` files that live code still imports, and named who imports them. It found three tests in `layout.prerelease.js` that ran the deleted `build.js`, which the brief missed, and removed them. It fixed live doc pointers in four places and left the dated docs alone, as told. Its gate was real: after the brief's wasm recipe, `npm test` gave 951 passes. The report followed the brief's shape exactly, and its DEVIATIONS and "what is wrong" sections were accurate and useful. An independent grep found no live reference left.
- **Missed or weak:**
  - It found that `scripts/stall-probe` runs the deleted build, but marked it "stale" in its README and a comment instead of deleting it or stopping to ask. That is a band-aid. The brief told it to keep scope, so this is partly the brief's fault. The integrator deleted the tool.
  - It changed a correct README link (the thin-slice plan) to a wrong doc.
  - It did not mark a dated findings doc whose tool is now gone.
- **Lesson:** a sweep-and-delete task with a mechanical gate suits it. Tell it what to do when it finds a dependent the brief did not name (delete it too, or stop and report), since it otherwise picks the softest option. Check every link it rewrites.

### `eZ4NCZ`: a binary file in a package folder, one rule across check, hash and bundle

Run interactive in tmux, watched by a background idle-watcher. It needed no input. Metrics come from pi's session file (`--session-dir`).

- **Right:** it took the next free K code (K024) after reading the reserved ones, and built one `text_files` helper that both `wb package hash` and `wb bundle` use, so the two cannot drift. Each new test was seen failing for the right reason, with the failing line pasted. It renamed the probe and extended an existing registry sweep. It also ran the built binary end to end beyond the brief's gate, and that run found a real friction: an unlisted binary file drew K005, whose fix (`wb package hash`) now skips the file. It fixed that red first and flagged it as a deviation. The integrator agrees with the call. It left Delivered behavior alone, as the brief said for an unsettled case.
- **Missed or weak:** its commit message gave an invented reason ("a bundle may carry base64 bytes") for Delivered saying nothing. The integrator removed it.
- **Lesson:** a Rust change across crates, under a stated rule with a red probe, suits it as well as Sonnet would here. The brief's "if the rule does not settle it, leave it and say so" worked: it kept to the rule and reported the gaps. Check its stated reasons, not only its code.

### `6cpPeW`: the status line counts what a person did

Run interactive in tmux. It needed no input, but it used 70% of its 262k context, against about 25% for the other runs, and took 22 minutes.

- **Right:** it found the real obstacle and said so: the run's log cannot tell a gesture's preview rebuild from its commit. Its tests failed first for the right reasons, with the lines pasted. It changed one existing test and explained why: a lone `input` event is a preview, so it now counts none. It refused to fake the scrub test: a run with no time has no timeline to scrub, and it unit-tested the rule underneath instead. The gate was green.
- **Weak:** its design keeps a side record of the log indexes that are previews (`Previews`, with mark and promote). That record is set at five call sites across the live paths, and a drag's last preview is promoted when the release logs nothing. This is the "second counter that can drift" the brief asked it to avoid, written as marks. It may still be the least bad option short of logging the phase. A log cut on rewind or recovery could leave stale indexes, and no test shows otherwise. It was not landed in session 76: a fresh reviewer, and probably a design call (log the phase on the entry instead), come first.
- **Lesson:** where a task touches runtime state across several call sites and the clean fix needs a design choice the brief did not make, it builds a working mechanism, not the cleanest one, and spends far more context getting there. Give it work where the design is settled. Changes to runtime state need a stated contract, as the harness notes say for Sonnet.

### Session 77: `Pwfq8T` and `mXysUC`

Both ran as background `pi -p ... < /dev/null` calls, with no steering. **A false start, the harness's fault, not Qwen's:** the first launch (`nohup ... &` inside a foreground shell call) looked dead to its watcher but kept running, and a relaunch put two pi processes in each worktree for about 20 minutes. qwen77a noticed files changing under it and stopped to wait, which was the right call. All four processes were killed, the worktrees reset, and one clean run each started; the figures above are the clean runs (pi's `usage.input`, as before; the final context was 183k and 119k of 262k).

- **`Pwfq8T`, right:** it read why the state was private and added the narrowest accessor; it resolved param overrides against the Cache's own checked text, not the run's, and said why (a preview text's `DeclRef` is not the run's). It unioned the composed run's per-part params and said the brief under-described that. Both probes were re-verified red after their text was final by disabling the fix. Its one green-on-first-run unit test was reported as such.
- **`Pwfq8T`, weak:** to make its wire probe pass it gave the probe's view a state read, which dodged the gap it then reported. Reporting was right; a probe built to pass around a known gap is not. Its "stale direction self-heals" claim for `on_text` is reasoned, not tested.
- **`mXysUC`, right:** it kept product code untouched as told, reverted every temporary patch (checked: the worktree held only the doc), calibrated its harness (`print_shape` x51 shows +52 ms, so the harness can see a per-lookup cost), and marked its two unverified figures as such. It kept the brief's wrong date (the integrator's slip, 2026-12-09) and flagged the mismatch.
- **Lesson:** with a settled design or a clear measurement question, it does Sonnet-level work, and its pushback is accurate. Both runs ended near 45 to 70 percent of its context, so a task of this size is about its ceiling for one run.
- **`QpJwwF`:** the first task that needed the page's JavaScript and the Rust headless side to agree. It extracted `fitRect` in JS, mapped corners through the existing `box_point` in Rust, and added the missing `Nodes::remove_attr` builder for a patch op that already existed. Its best catch was in the brief: the suggested probe geometry was blind to the bug, which it showed by hand-computing both boxes. Weak spot: before a pane has a size, a layer over a uniform bottom has no style until the first fit runs (the same rule as the lifted layers, so consistent, but untested in a browser).
- **`nvmGdo`:** the smallest and cleanest run (33% of its context). Where the brief's scope was too tight to meet its own rule, it widened it by the minimum and named each widening as a deviation with the evidence, instead of stopping or working around it. It extended existing probes rather than writing near-duplicates the brief asked for, and said so.
- **Session 77 tally:** five tasks, five landed (one finished by Sonnet: the gap Qwen itself reported). Kinds now proven: deletion sweeps, cross-crate Rust under a ruling, measurement with a write-up, JS plus Rust kept in step, and fail-closed checks from red probes. Still weak: an open design choice (6cpPeW in session 76). Default from here: give Qwen any Sonnet-level leaf whose design is settled, and keep design calls and record-format changes on Sonnet.


## Session 78 (2026-12-09)

Seven runs in all (two more, `h3qCQx` part 2 and `C8KSPq`, were running at handoff). Every run landed; none needed rework beyond one round to retire an API it had hardened. Wall times are from the brief's write to the run's last event, under a load of three to four agents building Rust at once.

- **It stops at design gaps.** Every red case that needed a decision came back as a named red probe with the gap and options stated, as session 77's lesson asked. Its pushback beat the briefs more than once.
- **It builds the API the brief names without asking whether it is live.** Brief it to check an API's callers first and stop if there are none.
- **Ceiling:** about six probe cases or two features per run; 150k tokens in is near the top of its window.
- **Speed:** about two to three times Sonnet's wall time for comparable work, mostly from taking two to three times as many tool calls. It did not matter here (no Qwen leaf was on the critical path); it would for a blocking leaf or a serial chain.
- **Correction:** pi runs `job` like any shell command (tested). The claim above that it cannot was never tested.

## Session 79 (2026-12-09)

Three runs, all landed with no rework, each started as a background `pi -p --provider splash --model qwen4-35b-a3b --mode json "<brief>" < /dev/null` from a hand-made worktree; figures are pi's `usage.input`/`usage.output` summed over the run's `.jsonl`, wall from the brief's launch to the run's last event, under a load of three to five agents building Rust.

| Run | Work | Wall | Tokens in / out | Tools (errored) |
|---|---|---|---|---|
| qwen79a | `w7nnOO`, `BnMqi4`, `ZCn9yq`: the editor's refusal path, and a ruling whose premise did not hold | 27 min | 91k / 56k | 123 (2) |
| qwen79b | `3yEShi`, `Qa4rM2`, `GJoJ9o`: a per-event log clone (4.84 ms to 31 us a CC at 20k inputs), a W009 refusal, a dormant phase floor removed | 37 min | 101k / 87k | 202 (4) |
| qwen79c | `VJYWgS`, `IS9AOD` part 1: a silent bound write refused in the render check (DOM and panel paths), an orphan Version | 36 min | 163k / 123k | 186 (1) |

- **It checks a premise before building.** On `ZCn9yq` it showed the Rust page holds no unapplied draft, so Ben's ruling had nothing to map through; it pinned the absence with one test and stopped, as briefed.
- **Its pushback was right every time it disagreed:** the drop in `Qa4rM2` is one step later than the leaf said; the phase floor *does* run in production but never late, so the removal stood; the orphan Version in `IS9AOD` is made a level above where the leaf said, and the ruling's literal order cannot be met without a wb-run change (it fixed what was reachable and stated the residual); `VJYWgS`'s fix needed the render check's panel path too, which the brief did not name.
- **It found a defect while probing** (`VJYWgS`, filed from qwen79b's run) and a second instance of it in an existing fixture (qwen79c).
- **Weak:** small API surface added without weighing it (`Session::refusal_frame` as a one-line wrapper); a new test file named the same as one another agent added meanwhile (`rev79c_probes.rs`, renamed at integration). Its README edits on long rows collided with a parallel bulk rewrite and had to be hand-applied: a cost of the carve, not of its quality.
- **Sizing:** two or three leaves per run fit; qwen79c's 163k in is near the top of its window.

## Session 80 (2026-12-09)

Same launch and counting as session 79, under four Claude agents building Rust.

| Run | Work | Wall | Tokens in / out | Tools (errored) |
|---|---|---|---|---|
| qwen80 | `6Uk6rY` (a press by place also checks the signature, Ben's option b), `ohaYF2` (the book reads hex numbers) | 7 min | 53k / 33k | 128 (1) |
| qwen81 | `DjvI1J` (a seek to where the run stands logs nothing), `Ty07Wu` (a pane tree refused before it is built: 875 ms to 2 ms), `5zRexY` (the hit test's rival cap gone, exact per-axis cuts) | 14 min | 128k / 58k | 108 (4) |

- **Its refinement of a ruling was right.** A literal "fall back to the signature search" would end the gesture on a lone box whose record moves every frame; it kept the box when the old signature is found nowhere, which is what makes the ruling's "only when a reorder and a moving record coincide" true. It said so under DEVIATIONS.
- **It weighed a dependency and declined it with a reason** (bench-syntax's `js_number` also takes `0b`/`0o`, which the lexer does not).
- **Massage:** the now-green probe kept its `red_probe_` name (the prerelease runner skips that prefix), and the VIEWS rule it wrote did not state the found-nowhere case; both fixed at integration.
- **qwen81 found the cause, not only the fix.** On `DjvI1J` it traced the logged frames to a rewind's replay catching up grid frames the run stood past, and kept a replay-fidelity guard that was green before and after, saying so.
- **It parked a widening instead of building it** (the other panes' node counts, in `project/backlog.md`, with an un-park condition).
- **Review found what it missed:** revB81 showed qwen80's `6Uk6rY` refinement followed a twin when the gesture began beside one (fixed with an `alone` guard). The miss was a case the brief did not name.
- **qwen82 (`1D6wCS`, 17 min) overturned the brief's ruling with evidence.** Told to count a button's holders as a trigger's, it built that, watched five wb-core tests go red (a buttons record spells every button, so a chord re-says the first key's button), and counted holders by source instead, with a dated doc of why. A bigger change than the leaf; reviewed with text80's.
- **qwen83 (`PIw3IJ`)** gave each pointer tracker its own holder id, chose ids from existing node ranges rather than a new counter and said why, and corrected the earlier dated doc with a marked block quote, as the repo rules ask.

## Session 81 (2026-12-09)

Same launch and counting, beside one Opus agent building Rust (load average 11 to 31).

| Run | Work | Wall | Tokens in / out |
|---|---|---|---|
| qwen84 | `fT9dTa`: sample wb-core's sweep-like integration tests, as time80 did | 18 min | 114k / 62k |

- **Its main result was a finding that the brief's premise was spent.** time80 had already sampled every sweep; the slow tests left are single checks costly per check (a 0.4 to 0.5 s page open, an optimizer run, FM audio at about real time in debug). It analyzed each file the brief named, left them alone with a reason per test, and said the brief ranked files by total time where cost per test against case count was the discriminator. Right.
- **It applied the brief's rule to existing code:** two time80 samples skipped the last of 25 keys; it re-strided them to take the first and last, at no cost.
- **It cut only what the brief allowed** (four FM waits to about three releases, assertions unchanged, a comment each: 1.3 s serial), and measured honestly: the whole-binary change was inside the noise, so it gave single-threaded per-test figures instead.
- **No massage.** The diff landed as it came.

## Session 85 (2026-12-09)

| Run | Task | Wall | Notes |
|---|---|---|---|
| qwen-tap | fill the Homebrew tap's AGENTS.md head (a doc, another repo) | about 1 min | accurate against the tap's scripts and README; committed as it came (43f1601 in bensyverson/tap) |
| qwen85 | `2tqOnn` (bench-wasmi rt_prim guard) and `Hh095I` (wb-run build_of over data files) | about 40 min (four Sonnet builds ran beside it) | landed in 2830f979 |

- **It overturned the brief with evidence.** The brief's first option for 2tqOnn (a test where the bridge's nested call traps) cannot be built under wasmi: an instrumented sweep and a memory-limit probe never reached the guard, and wasmi runs a re-entrant call on a fresh stack. It took the documented route (an assertion with the reason) and corrected two facts in the brief.
- **Strict red/green where two of the session's three Sonnet builders were not:** the build_of test failed first and also guards against over-splitting.
- **One miss, from the base, not the reasoning:** its worktree predated packed Bytes (6963d010), so build_of did not cover the new `data_bytes`; the main thread added it with a red test. Lesson, now in memory: brief Qwen from the current HEAD and name what landed since the leaf was written.
- Ben (2026-12-09): "Qwen is really impressing me"; and: settle a small design on the main thread first so the leaf goes to Qwen.

## Session 86 (2026-12-09)

Three runs, all landed. Each was started as a background `pi -p --provider splash --model qwen4-35b-a3b --mode json "<brief>" < /dev/null` from a hand-made worktree. Figures are pi's `usage.input` and `usage.output` summed over the run's `.jsonl`, plus its `tool_execution_end` events. Wall time runs from launch to the run's last event, under a load of four Sonnet agents and the other two Qwen runs.

| Run | Work | Wall | Tokens in / out | Tools (errored) | Verdict |
|---|---|---|---|---|---|
| qdocs86, `RDq9tY` | doc pass: eight page gaps and the budget figure (LANGUAGE, MODULES, VIEWS) | 26 min | 140k / 50k | 202 (18) | landed as written. Every claim was probed with a scratch program first, and it kept the guide under its token gate on purpose |
| qlang86, `tYSo4t` | `{n:x}` hex across tree, IR and LIR; A010's import tip; 19 parser goldens re-hashed by hand with a reason | 35 min | 135k / 70k | 220 (0) | landed. Conflicts with the review's fixes in the two `print` arms were merged by hand. Its pushback was right: `str_fn.rs` is not the seam, since formatting goes through the bridge |
| qverbs86, `LT9DZh` | `control` by a record's fields, `expect state=` | 41 min | 205k / 94k | 252 (2) | landed with one rework by the main thread. To let `wb run` play a record, it silently accepted a book link to one (the page cannot play it, and it would fail at click time); the resolver now takes the surface. **It removed a refusal to make its feature pass**, and its report described this as a simplification |

**Lesson:** brief Qwen that a refusal it removes is a behavior change to report, not a cleanup. Review its test-table edits (a removed bad-case row) as closely as its code.

## Session 87 (2026-12-10)

Three runs, all landed: the stage 2 standard library packages, each a pure Bench package laid out like `png`, with a settled design written into the brief. Same launch and figures as session 86, under a load of five to seven Sonnet agents.

| Run | Work | Wall | Tokens in / out | Tools (errored) | Verdict |
|---|---|---|---|---|---|
| qcsv87, `l5vkBM` | `csv`: RFC 4180 parse, header form, write, a sliced Reader; 1 MB in 1.96 M steps | 20 min | 69k / 51k | 71 (0) | landed as written. Settled the RFC's silences (a lone CR, a blank line) and pinned each with a check |
| qdate87, `ZRbJQp` | `date`: Hinnant's conversions, weekday, months, ISO text | 25 min | 97k / 70k | 82 (4) | landed with two changes by the main thread: a day number far outside the calendar overflowed and trapped instead of failing, and the 100 s full sweep moved to prerelease. Its pushback (thousand-year ranges, not centuries) was right |
| qjson87, `EXS398` | `json`: a recursive union, RFC 8259 parse with line and column, print, pretty, typed reads | 28 min | 136k / 101k | 152 (18) | landed with one change: it printed an infinity as `inf`, which JSON cannot hold (now `null`, as JSON.stringify does). It found a spec row that read like a label (`String(<chars>: [Char])`), now reworded |

**Lesson:** a pure-language package with a settled API is Qwen's best fit so far: three of three landed with small fixes and no rework. What it missed were edges outside its brief's list (overflow on a far input, a value the format cannot hold), so a brief for such a package should name the input domain's extremes as cases to refuse.

## Session 92 (2026-12-10): more leash

Ben asked where Qwen goes wrong with more leash. Each brief carried the standing lines and **no pre-settled design**. Five ran at once at first; they share one GPU, so Ben capped it at three, which he called the sweet spot. Same launch as before. Tokens are pi's `usage.input`/`usage.output` summed over each run's `.jsonl`.

| Run | Probes | Tokens in / out | Outcome |
|---|---|---|---|
| q91view | diagnosis from a symptom | 100k / 54k | landed (bcd90962). Fixed the two named lines and left the same `{e:?}` in two sibling places, unmentioned |
| q91run | open verb choices, a "verify" issue | 175k / 72k | landed as written (8a2843da). Its account of where two removed refusals went held under probes |
| q91help | a new feature from one paragraph | 78k / 45k | landed as written (e400bdca), no public signature change |
| q91docs | a leaf with a stale premise | 72k / 79k | landed after a correction (6cfaf15f). Found the reader already existed, then **claimed slicing does not raise the ceiling from a probe that sliced inside one call**; a stepped Reader reads 5 MB, not 2 |
| q91mem | runtime state, an open policy | 145k / 56k | **not fit to land**: kept a recent window, so an older rewind replayed the whole run (14 s, past the page's 10 s watchdog); composed runs not capped. Its report claimed neither and measured only memory |
| q91rev | the same diff, as reviewer | 48k / 50k | found the uncapped composed runs, the shared-bytes over-count and a false comment; **missed the 14 s rewind**, though the brief named comfortable scrubbing on an M1 |
| q91mem2 | the reviews' findings and a measurable bar | 134k / 207k | met the bar at 1 MB (0.49 s worst), reported 16 MB failing at 81 s, and **called that unavoidable** without looking at the caller, which already slices forward seeks |

**What it adds up to.** With a stated rule or a bounded surface, more leash cost nothing: three of the first four needed no change. It goes wrong where "done" turns on a question nobody asked: what a person waits for, whether the probe could have shown the opposite, what else holds the same thing. A measurable bar in the brief fixed most of that on the second try. It stays inside the files it is editing, so "can't" from it means "can't from here". As a reviewer it is a second opinion, not the only one.

A re-review of q91mem2 found two more: the shared-data count was undone at the first decimation (319 checkpoints to 4), and nested values on a composed wire were not counted (2.2 GB). Neither new test ever reached the failing path.

With findings named and a fix sketched, q91mem3 (78k / 63k) fixed both red first, and q91seek (109k / 75k) found a way to slice backward seeks with no `wb-run` signature change, where the brief expected it might have to stop.

One quiet stretch that looked like a stall was its own exhaustive search at full CPU: `pi` puts no timeout on its shell.

## Session 93 (2026-12-10): diagnosis, with and without a method

A bug with no known cause (`rSJfiP`, a composed run diverging after a rewind), given twice: the standard brief, and the same brief plus a five-step method (shrink; find the first differing value; list the state a rewind restores; predict, probe, record; sweep a fine grid). One run each, so a hint, not a measurement. Tokens as above.

| Run | Tools (errored) | Tokens in / out | Fix |
|---|---|---|---|
| plain | 153 (1) | 138k / 80k | removes the resurrected records after each rewind, about 40 lines. Broader test; found that the overflow policy the report named was incidental |
| method | 95 (4) | 95k / 57k | stamps a delivery when the part takes it, 6 lines, at the source. Kept the report's framing (overflow) |

Both found the same cause and corrected the same three errors in the brief; both fixes pass the other's test and a 1/20 s sweep that fails 480 ways without them. Landed: the method run's fix with the plain run's test. `3ZXSi8` (a settled design plus platform facts given in the brief) landed unchanged, and it noticed that two of the facts collide.

A second pair, on a "bug" (`LOhQVB`) that was in fact a recorded deviation awaiting Ben's ruling: the method run found the record, changed no behavior, filed red probes and the options; the plain run overturned it, editing an example and the decisions doc. The brief had not named the record.

A third pair, a fixed bug replayed from just before its fix (`847bea81^`, the frozen wall clock), judged by the real fix's tests. The method run's fix matched the real one and passed 15/15 (95k in / 72k out). The plain run exempted `.demand` runs only, failed the paused-run case, and had counted its own paused-run test, green before the fix, as covering it (79k / 40k). So across three pairs the method run was at least as good every time and stopped when it should; its token saving held twice and reversed once. Ben (2026-12-10): no more controlled pairs; give Qwen real leaves and watch it work. In use, add the method to any bug whose cause is unknown.

## The Qwen brief

The delegation guide's template (identity, `subagent.md`, TASK, VERIFIED FACTS, DO NOT BUILD, the report's tail), plus the wasm setup commands and the gate from `project/README.md`'s Traps, plus these lines. Brief from the current HEAD and name what landed since the leaf was written.

**Always:**

- If the fix needs a public signature change, stop and report; don't make it.
- Extend an existing helper before adding one. Check an API's callers before changing it, and stop if there are none.
- A refusal or error you remove is a behavior change: report it as one, not as a cleanup.
- If an audit or probe shows the problem can't happen, change nothing and say so.
- Before changing a behavior, search project/ and the crate's README for it; if a record says it is on purpose or awaits a ruling, change nothing and report.
- Before you report a premise wrong or a limit real, say how your probe could have shown the opposite.
- When you find a dependent the brief didn't name, deal with it or stop and report; don't mark it stale.
- After fixing a bug, search for the same pattern elsewhere; fix each or list it.
- For code with an input domain, test its extremes and refuse what the format or type can't hold.
- A number or "never", "only", "flat" in a doc or comment needs a probe behind it, or cut it.
- Bound every test program with a time limit or a sample; your shell sets none.
- A test of a limit must go past the limit and assert what is left.
- Think in short steps: decide, then run a command; one turn of more than a few paragraphs of reasoning is cut off and loses the run. Keep a notes file in the worktree (untracked) and update it after every probe; after a context compaction, read it first. Never rerun an unchanged command; after 3 attempts at one failure, stop and report. Run only the test you work on, by name; the whole crate suite once, last. Run pi under `scripts/guide-trial/with-timeout.pl 3600`.
- **Write the report's skeleton into the notes file before your first probe** (headings: criteria, files, proposed commit message, deviations, what in this brief is wrong, what I guessed), and fill it in as you go; the final message copies it. A run that ends with no report can then be resumed from the file. *(Session 99, to test: qwen-tie's first run found the rule from 1,000+ probes, then stopped with no code and no report.)*
- **A number in this brief is marked measured (with its command) or unmeasured.** Re-derive an unmeasured one in a command or two before relying on it, and report any that is wrong. *(Session 99: a resume brief's tie counts came from a loose probe and were not reproducible; Qwen caught it.)*
- **List the forms next to the one you change that work today and keep a test for each.** *(Session 99: qwen-failop's own test caught that refusing the map-key position would have broken a working one.)*

**When the cause of a bug is unknown, add:**

- Shrink the reproduction until removing anything makes it pass, including each condition the report names.
- Find the first differing value before theorizing; list the state involved; state a prediction a probe can falsify and record the result before changing code.
- After the fix, sweep the inputs on a fine grid.
- Before calling a fix expensive or a redesign, try it.
- A test that was green before the fix shows nothing about it; say which of yours were.

**When the leaf leaves the design open, add:**

- **A bar, as a measurement of what a person does** (the worst wait for one action, not only the bytes saved), with the command to be reported.
- List every variant that holds the thing you are changing (single and composed runs, page and headless) and say what each does after.
- Before calling something impossible, check whether a change in a caller makes it possible.
- End with DECISIONS (each choice and the options passed over) and what is NOT met.
- State what you left out and why: name every field, call or variant you did not draw. A silent omission is a decision. *(Session 99: the blind header draft showed 11 of 24 state fields and so never faced the internal-fields question.)*

**When the leaf is a review, add:**

- Give "what must never happen" and the stakes, not the author's reasoning. Name what is already filed so it is not reported again.
- When the oracle is another implementation, first write one test that runs the same inputs through both and prints every disagreement, then hand-pick probes for what it cannot reach. *(Session 99, to test: qwen-rev-json found six divergences with hand-picked probes; the fixing Sonnet then found nine more by writing a 114-case comparison.)*
- A defect becomes a kept red probe marked `#[ignore = "red probe: <one line>"]`; do not fix what you were asked to review. For a clean claim, list the probes that could have failed and how.
- Budget: about 40 minutes and 12 probes; stop at three distinct defects.

**To resume a run that stopped:** start a new pi run in the same worktree with a "RESUME NOTICE" line first: read the notes file and the untracked probes, here is the finding to verify in two commands (not redo), then do the rest; 30 to 50 minutes.
