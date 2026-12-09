# Qwen4 as a delegate: findings (session 76, 2026-12-08)

Ben asked to try Sonnet-level leaves on Qwen4 35B-A3B through `pi`, reviewed carefully, to build an instinct for which tasks it can take. This doc keeps one row per run, and the lessons drawn from them.

**How a run goes.** There is a hand-made worktree (`git worktree add .claude/worktrees/<name> -b wt/<name> main`) with `node_modules` linked. The brief stands on its own: pi cannot reach `job`, so the integrator claims and closes the leaf. The run is `pi -p --provider splash --model qwen4-35b-a3b --mode json "<brief>"` from the worktree, and its JSON events go to the scratchpad. The integrator snapshots and squashes it like any agent's branch, and checks the work independently (its own grep, its own read of the diff), not from the report. The token figures are pi's `usage.input` and `usage.output` summed over the assistant messages in the JSON events (a short Python read of the run's `.jsonl`).

**Driving it (changed after run 1).** The second and third runs were started the same way, as background `pi -p` calls, and both sat idle: about 0.3 s of CPU, no JSON event at all, one for 18 minutes. **Cause, confirmed:** `pi -p` reads stdin until it closes before it starts. Neither stalled run left a session file under `~/.pi/agent/sessions/`, so pi had never begun. Two runs with the same tiny prompt showed it. Fed from `(sleep 25) |`, pi answered after 26 s. Given `< /dev/null`, it answered after 2 s. A background shell can hand pi an open stdin that never closes. **Always pass `< /dev/null` to `pi -p`.** Ben's call (2026-12-08): a Haiku agent drives each run instead. It starts pi interactive in tmux, watches the pane, answers any prompt within the brief's rules, nudges it when it is stuck, and saves its report and the session file for the metrics.

## Runs

| Leaf | Kind | Wall | Tools (errored) | Tokens in / out | Verdict |
|---|---|---|---|---|---|
| `5Gy1eI` | Deletion with a reference sweep: three JS-era tools and every live pointer to them | 574 s | 49 (2) | 41k / 20k | **Good.** Landed as bc09afa6 with two integrator touches |
| `eZ4NCZ` | Rust behavior change across three crates under a ruling, with a red probe to turn green | 520 s | 80 (5) | 57k / 27k | **Very good.** Landed with one integrator edit, to its commit message |
| `6cpPeW` | Runtime-state change in the page core's live paths (count a person's inputs apart from T) | 1,350 s | 123 (2) | 126k / 86k | **Works, not landed.** Gate green; its design (a side record of preview log indexes) needs a review first. Kept on branch `qwen76b-result` |
| `Pwfq8T` (session 77) | Rust change across three crates under a settled design, with a red probe to flip and an open question (does a wire stale the same way?) | 1,476 s | 170 (5) | 146k / 61k | **Very good.** Right fix on the named path; answered the open question with a probe; found and reported a gap the brief missed (DrawnOn ignores params) rather than patching around it. A Sonnet agent closes that gap before it lands |
| `mXysUC` (session 77) | Measurement and a findings doc, no product code | 1,368 s | 151 (5) | 71k / 70k | **Very good.** Traced, counted with a temporary patch (reverted), ran interleaved A/B rounds against a calibrated harness, wrote a doc with commands per figure; verdict "not worth fixing". Spot checks agree. Caught a stale tool README |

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
