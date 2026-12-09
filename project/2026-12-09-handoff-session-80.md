# Handoff: session 80 (2026-12-09)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**v1's code tail is closed; what remains is the release.** Every leaf of v1.2 (`BI6Bzz`, the page) is done and every commit this session is reviewed. Left before the v1 release: the Rust suite's last 6 s (`4uPY4Y`, open: 36 s quiet against 30; `npm test` is about 13 s), Ben's final M1 pass on the release build, and the publish itself (outward-facing: Ben says go).

## What landed (d46d1500..HEAD)

| Commit | What |
|---|---|
| 2dfebf9d | `6Uk6rY`: a panel press by place also checks the signature (Ben's option b); `ohaYF2`: the book reads hex (qwen80) |
| a7c80ae5 | ver80 verified 893eadf6 (nothing serious); its probes |
| 4f5205e4 | rev80 reviewed f8f0cfae and 0b6b9aa4: the caret rides the heal step; every shipped example passes the render check with no W009 |
| f9c950cb | `IS9AOD`: a refused prepare takes its Version back (`remove_version`, `Owned::release`); a refused retext keeps the drag (mem80) |
| 64654b5e | `1kLYl3`: the run releases at the head what the page let go of while scrubbed; `Downs::holds` (hold80) |
| 8ca7725a | `rQcIK5`: a step applies only when it makes the box the frame's text; deferred during IME composition (heal80) |
| ee38c6f2 | `4uPY4Y` part 1: sweeps and long runs to prerelease, each with a fast sample (time80) |
| e9e27b1c | revA81 reviewed f9c950cb and 64654b5e: nothing serious (AddressSanitizer clean); safety notes corrected |
| bfd3b9f3 | revB81 reviewed 2dfebf9d and 8ca7725a: a press stays off its twin; a file switch's step is taken whole; every IME-deferred step queued |
| 162ff40e | `DjvI1J` seek to where the run stands is a no-op; `Ty07Wu` pane tree refused before it is built; `5zRexY` hit test with no rival cap (qwen81) |
| 3a97d902 | `I7QMlM`: an input's payload is typed (`Payload::Value` or `Payload::Text`); a rebuild's text is held once, a changed one as a patch; a minute's drag on a 100 KiB entry grows about 27 MiB, was hundreds (text80) |
| d2505a1e | `1D6wCS`: a button's holders are counted by source (qwen82, which overturned the brief's ruling with five red tests) |
| 9363b284 | revC81 reviewed 3a97d902 and d2505a1e: text table sweep no longer quadratic; buttons records with no place delivered; drag budget checks its rebuild count |
| cf29ec7e | `PIw3IJ`: each pointer tracker is its own holder, `Source::Pointer(u32)` (qwen83) |
| f39c1ec0 | `4uPY4Y` part 2: guide-trial's headless-browser waits stubbed (one prerelease test keeps the real path), doctests to prerelease, two long wb-core runs cut (time81) |

**Reviewed:** everything through 9363b284. **Unreviewed:** cf29ec7e (small, fail-closed: a fresh reviewer should rerun `revc81_button_sources.rs` and the hold tests) and f39c1ec0 (tests and the hook only).

## For Ben

1. **The glossary's dropped terms** (end of `bench/GLOSSARY.md`) from session 79: still yours to veto; nothing to do otherwise.
2. **Rulings this session** (main thread unless marked; each in its leaf):
   - `1kLYl3`: at the head, the run releases what the page no longer holds (the log records that the person let go). Passed over: the history wins until the next input.
   - `rQcIK5`: a heal applies only to the box it was made for, else the page sends its whole box. heal80 used the frame's own length and hash instead of a base on the step (no wire change). Known edge, not filed: a stale undo step that misfits would send the whole box and the core would take back the undo.
   - revB81's finding 4: a whole-text step (file switch) is taken outright; a key typed during the switch is dropped.
   - `I7QMlM`: rewind stays free, so every log entry stays; fix the copies (shared text, patches). Passed over: collapsing a drag's previews at release.
   - `5zRexY`: no cap; exact per-axis cuts.
   - `1D6wCS`: buttons count holders. qwen82 showed counting records breaks chords and counts sources instead (`project/2026-12-09-button-holders-by-source.md`).
   - `PIw3IJ`: each pointer tracker is its own holder.
3. **The release** needs your go to publish (GitHub release, Homebrew tap) and your M1 pass on the build.

## Qwen

Five runs (qwen80 to qwen83), all landed; rows in [the findings](2026-12-08-qwen-delegation-findings.md), "Session 80". 7 to 17 minutes a run, 53k to 128k tokens in. Best moments: it improved a ruling (6Uk6rY's found-nowhere case) and overturned one with red tests (1D6wCS). Review found one miss in five runs (a twin case in 6Uk6rY no brief named).

## Lessons

- **Read the commit's own exit, not the backgrounded job's.** `git commit ...; echo "exit $?"` exits 0 whatever the commit did; I closed `IS9AOD` and removed its worktree on a failed hook (a 5 s wall-clock test at 5.31 s under load). From then on: `if git commit ...; then echo COMMITTED; else echo COMMIT-FAILED; fi`, and close leaves only on COMMITTED.
- **A type change on a shared struct breaks parallel branches' new tests at merge.** text80's `Payload` (good: the compiler found every stale read) failed the commit on two test files that landed after it branched. Before squashing a branch that changes a shared type, `cargo test --no-run` the combined tree, then `cargo fmt`.
- **The suites' budget figures were stale for weeks.** The Rust suite was 98 s and the JS suite 57 s on a quiet machine while AGENTS.md said 15 to 22 s and 14 s. Measure quietly at session start when the hook warns.

## Next, in order

1. A fresh reviewer on cf29ec7e and f39c1ec0.
2. `4uPY4Y`: the Rust suite from 36 s to under 30 (options in its last note; cargo-nextest would be a new dev tool, ask Ben).
3. The release: `scripts/release-wb/README.md` (CI by hand, `build-all.sh` on the Mac, `publish.sh` dry run, then `--publish` on Ben's go, then `homebrew.sh`).
4. Ben's M1 pass on the release build; then Chapter 2 (`UMJPBs`).

## In flight

Nothing: no agent running, no worktree left.

## Prerelease at wrap-up

`npm run test:prerelease` at f39c1ec0, **exit 0**: prerelease JS 18 pass, 0 fail (one new: guide-trial's real sleepy path); Rust ignored tests and doctests 70 pass, 0 fail (including the drag memory budget, each drag under 100 MiB). The hook's own lines at f39c1ec0, quiet M5 Pro: npm test under 30 s, `rust: tests built in 2s, ran in 36s`.
