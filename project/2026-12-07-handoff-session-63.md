# Handoff: session 63 (2026-12-07)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Ben asked for speed toward a fully functional workbench, Sonnet for every subagent (memory: default-to-sonnet), and parallel agents even on a shared file when they work in different functions. Mid-session he ruled **no size work until the first finished workbench**, then one targeted size pass (memory: no-size-work-until-workbench; size follow-ups parked in project/backlog.md).

## Where the page stands

Since session 62 the Rust page gained, all on `main`:
- an edit taken in place keeps a tick or frame Program's state when its state type is unchanged (Ben's option B); a demand Program re-inits (main thread's call, in the delivery decisions);
- the session recovery bounded (a loss cap that trips, a job during a replay deferred and answered after it, a recovered text that says so, `RECOVER_THEN_TEXT`);
- the status line's run half (T, "after N inputs", paused), the Grip commit's move count (ABI 13), every file opened through `load_texts` (the `load` exports retired);
- the Debugger pane wired in (calls and hooks stepped on the IR interpreter, the step's span marked in the editor);
- the workbench page's stage 3: view cells, stacks with hits, page Controls (`page.out.<control>`, `page.out["<part>.<control>"]`, `.hide`), keys with S121/S129/S130, extent words and anchors (S256);
- fifteen checker messages the dogfood legs hit, reworded with fix-its;
- the GPU proof pass: floor, clamp, convert and ranged integer operations proven trap-free, so shade's noise draws on the GPU;
- audio out (an audio clock, Mono and Stereo blocks, an AudioWorklet) and package files, presets, tests, downloads and actions;
- the page core cut from 2,225,542 to 2,059,104 bytes gzipped (then size work stopped).

## Next

Ben's goal: a fully functional workbench, as fast as possible.

1. **Check the republished artifact by hand** (https://claude.ai/artifact/W8Du6bgREgsBTf7DuTQ3jJ, Lens Bench at `21b10edc`): no agent opened it. Then **hear the FM synth in a real browser**: hWZ0LG's criterion 7FU (real playback, underruns under load) is unevidenced because headless gestures did not fire `pointerdown`. A bundle of `web/test/fixtures/fm.bench` and one click settles it.
2. **Review before building on them** (each crosses review.md's triggers; no reviewer has read them):
   - `21b10edc` audio and actions (ABI 14, a new run pacing, an AudioWorklet, the action entry in the language, downloads). It is the biggest unreviewed change; split it between two Sonnet reviewers (audio; packages and actions);
   - `ce93cac9` the GPU proof pass (a soundness claim: what it admits is emitted with no trap);
   - `b60773f4` workbench keys and extent words;
   - `8ccc597c` the Debugger pane, `41b20d27` the rebuild prepare/commit split, `bfd32920` the checker messages.
3. **eWoDnA** (Lens Bench and the FM synth in the Rust page, and the kit/core invariant audit) is the "fully functional" milestone: its blockers fecTEO, KzxoGR, XbeuRt and hWZ0LG are landed or have only browser evidence left. Unblock it and give it to one Sonnet agent with the invariant list.
4. **Finish the workbench page (4jWnye):** panels and Grips in the workbench page (a GripHost over the composed run; `bench_event` returning a commit), Controls with `to:`, and sliders that commit to the text (a decision in project/2026-12-07-workbench-files-in-the-page.md, decision 6).
5. **Then:** P8lnWi's last two (unwatched slices after the first; rewind detection by length); 4Czla0's aggregates (Afl3jB) on the GPU; the action gaps pkg63 listed (an edit that does not build, `[Work]` defaults, per-action budgets; the media type is coarsened to text or binary); the playground's action has no specific test; KaGZWY (the in-page agent).
6. **At 0.1.0:** re-sweep the ~84 open issues against the Rust core with red probes (Ben agreed this is the time to close many).
7. **After the first finished workbench:** one targeted size pass (backlog, "Page core size follow-ups").

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| A demand Program re-inits on an edit; only tick and frame Programs keep state | keeping state for demand too | if Lens Bench's init work moves into step |
| A step sent to the run keeps its id: settling closes the typing group, so undo breaks at each settle | the history answering an unknown step with the nearest one | if undo granularity at settles bothers people |
| The four dogfood questions taken as recommended (three-step float-to-int in gpu; no action state before a press; all-or-none edits with each refusal listed; Param fields keep no default) | the other options in the findings doc | Ben may overrule any |
| A recovery superseded at the runner: the core sends the text with the kept log (`RECOVER_THEN_TEXT`) | the runner telling the page; a bare WB003 note | if the runner ever learns job kinds |
| R7: rebuild split into a fallible prepare and an infallible commit | a trial rebuild | — |
| Name stripping only in the release profile (native release binaries lose symbols too) | a global wasm rustflag | if native release backtraces matter |
| A refused page-Control input is said in the pane though no page path provokes it (untested defense) | dropping it | — |
| The security issue Ss0skm canceled: the Rust page has no markup parse (closed tag and attribute tables) | keeping it open | if a raw-markup path is ever added |
| fm-haiku's leg not kept (it saw the parent's context, not blind) | keeping it | — |
| The Haiku issue sweep closed 38 JS-kit-only issues as retired, not as fixed | checking each against Rust now | Ben: re-sweep the ~70 left at 0.1.0 with red probes |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `12d256e1` | rev63b: a second slider move swallowed, frame traps shown, trace file labels, the page-tree cap |
| `abffe2e4` | dogread63: the actions, audio and GPU dogfood findings (eight blind legs), drafts' missing facts |
| `b80a71b5` | state63: state kept across an edit (TLXWIk), a held value read after a re-init (zkfuhr) |
| `90ebb8fb` | rev63a: a sent step keeps its id, moves never fall behind, IME and pane fixes |
| `4e59fbed` | recov63: the recovery bounded (P8lnWi R2 to R6, R8 part) |
| `9931d4c4` | size63: the core cut by 166 KB (77ezaR) |
| `8ccc597c` | debug63: the Debugger pane in the page (KzxoGR) |
| `6787ef90` | status63: status line run half, late WB002, Grip move count ABI 13, load_texts (P3xT81, fecTEO) |
| `8c81b66f` | wbpage63: view cells, stacks, page Controls, .hide (4jWnye part 2) |
| `41b20d27` | fix63: rebuild prepare/commit (R7), load exports retired, linear pane trees (gdoT6V) |
| `cbcdda5d` | rev63c: page wires type-checked, the recovery flag cleared |
| `bfd32920` | msgs63: fifteen checker messages |
| `b60773f4` | keys63: keys, scoped page.out, extent words (4jWnye part 3) |
| `ce93cac9` | gpu63: the GPU proof pass, shade's noise on the GPU, per-view surfaces (l6SBdi, 4Czla0 part) |
| `21b10edc` | audio63 + pkg63 (merged by merge63): audio out (hWZ0LG), package files, presets, tests, downloads, actions (9zDPKX, GUsoRN, XbeuRt) |
| (this commit) | this handoff, and the JS kit's license test reading only JS-kit manifests |

## Open

- **Prerelease at wrap-up** (`21b10edc`, load high): test:kit 5,270 (5,242 pass, 27 skipped, 1 fail); prerelease JS 709 of 709; Rust ignored tests pass. The one failure was the JS kit's license test reading wbpage63's Bench packages under `examples/workbench-page/`; fixed in this commit (it now reads only manifests with an `entry`). A mid-session rerun was not done.
- **Merges that needed hand fixes** (each in its commit): tests whose `let n: int = 3` became provable after gpu63 (now overflowing literals); msgs63's "drafted" messages for `f32 in` and `action` retired once those were built; two `MODULES` array lengths in wb-bundle; `cargo fmt` after resolutions. Lesson: run `cargo fmt` and clippy after every hand resolution, before the hook.
- **Merging two stale agents at once** worked well through a merge agent (merge63) that squashed both snapshots into a fresh worktree and ran the gate, leaving the commit to the integrator.
- **Untested on purpose:** a refused page-Control input is shown in the pane (no page path reaches it).
- **Harness:** subagents' Write of a REPORT.md under scripts/*/legs was refused for some legs; the main thread saved their reports.
- **From earlier sessions, unchanged:** project/2026-12-07-handoff-session-62.md, "Open".
- **Nothing in flight.** Every agent is integrated and every worktree removed.
