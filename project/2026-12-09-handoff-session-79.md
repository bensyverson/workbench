# Handoff: session 79 (2026-12-09)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**The JavaScript kit is retired, and v1's remaining tail is small.** `kit/` is gone (the last commit that holds it is `f17fc1ef`). The live Bench docs and kit packages moved to `bench/`, and the hook now runs only the web, scripts and crates wasm tests and the Rust gate. v1 items 1, 3, 4 and 5 are done. Ben ruled the hosted demo out of v1 (parked in `project/backlog.md`). Ben's M1 Air pass "so far so good". **Left before the v1 release:** `6Uk6rY` (ruled, build it), `IS9AOD` (measure 30 MB per minute of package-drag growth, plus a wb-run residual), `ohaYF2` (the book reads hex numbers), a verifier on `893eadf6`, the reviews of the last three commits, and Ben's final M1 pass.

## What landed (f17fc1ef..HEAD)

| Commit | What |
|---|---|
| d974d03d, 45136fdc | The JS kit retired: kit/, spike/, test/, about 50 JS-only tools and the JS examples deleted; kit/bench moved to bench/ with bench/GLOSSARY.md; AGENTS.md, README and 134 files' references reworded (kit79, rev79a) |
| c252de4b, ca353565 | A package-file Version stored as a patch on the opened files: a 60 s package drag keeps 26 KB of file text, not 29.5 MB (mem79; rev79b's two-files-at-one-path fix) |
| abb69748 | Branch release: a chord's other button stays down in the release record; F1 verified (ver79) |
| 7f6db708, f8f0cfae | Editor refusals: a refused edit answers a frame with its H012 row and the step that puts the box back; a refused commit is listed once; undo and redo clear a file's row (qwen79a, fix79b) |
| 2bb38ffd | No whole-log clone per MIDI event or slider write (4.84 ms to 31 us a CC at 20k inputs); W009 for a member-typed bind; the relay's dormant phase floor removed (qwen79b) |
| 9f53e6e3 | Params in force recorded in a run record and compared on replay (N005); `"rebuildInits": null` no longer written for a record that lacked it (rec79, rec79b) |
| c593abfa | rev79c's red probes, since made green |
| 0b6b9aa4 | W009 for a bound input over a target with no literal to write (DOM and panel paths); a refused retext boxes no Version (qwen79c) |
| 893eadf6 | An up lands only where the kept log holds a place it lets go of; the branch's swallow marks retired; an up costs flat in the log's length (fix79a) |

**Reviewed:** everything through 45136fdc, by rev79a (the retirement), rev79b (Version overlay and 2bb38ffd), rev79c (abb69748 and 7f6db708) and rev79d (9f53e6e3); their fixes and probes landed. **Unreviewed:** f8f0cfae (the editor box heal), 0b6b9aa4 (qwen79c) and 893eadf6 (fail-closed input routing: a fresh verifier reruns its reproductions first).

## For Ben

1. **The glossary's dropped terms** (end of `bench/GLOSSARY.md`): about 25 JS-era terms (Dialect, Skin, Dream Code, Definition API, ...). Kept terms are the ones Bench and the page still use. Veto any you want back; otherwise nothing to do.
2. **Rulings this session** (each in its leaf or doc):
   - Ben: the hosted demo is not in v1 (`DvQsZm` canceled, parked in `project/backlog.md` with its un-park condition).
   - Ben: `6Uk6rY` option (b): a press continuing by place also compares the signature, falling back to the signature search when it changed.
   - Main thread: an up is decided by the kept log's holds, not marks (`Nnfj9g`; superseded the session's earlier orphan ruling "even after another seek", which review showed wrong).
   - Main thread: a refused edit is healed by the core (the frame carries the undoing step); web/ holds no decision (`e1kwcX`).
   - Main thread: kit/bench moves to top-level `bench/`; START.md and API.md retire for `guide/`; trial runs and JS tools go (git keeps them); `npm run typecheck` stays, over web/ and scripts/ (overrode r5jDw0's "delete typescript"); the crates' JS wasm tests stay.
   - Main thread: params in the record, option B of `project/2026-12-09-params-in-the-record-design.md`.
   - Main thread: render check refuses a member-typed bind (`Qa4rM2`); the relay's phase floor removed (`GJoJ9o`); a refused text edit answers a frame (`BnMqi4`); undo and redo clear a refused-edit row.

## Qwen

Three runs, all landed with no rework; rows in [the findings](2026-12-08-qwen-delegation-findings.md), "Session 79". Its premise checks and pushback were right every time it disagreed (e.g. `ZCn9yq` had nothing to build: the Rust page holds no unapplied draft). Weak spots: small API surface added without weighing it; a test file named the same as one another agent added meanwhile. Two or three leaves per run fits; 160k tokens in is its ceiling. Recommendations from session 78 stand.

## Next, in order

1. **Verifier on 893eadf6** (fail-closed): rerun `up_by_state.rs`, `rev79c_probes.rs`, `branch_release_verify.rs` and `js_defects_timeline.rs`, and hunt for a real input now swallowed (an up that partly matches, a gamepad record that presses one button while releasing another, an up during play while later inputs move into the kept log). Opus.
2. **Review f8f0cfae and 0b6b9aa4** (one reviewer: the editor box heal's caret and scroll, W009's unwritable probe on real workbenches: does any shipped example now fail its render check?).
3. **`6Uk6rY`** (ruled (b); probe `red_probe_a_press_does_not_reach_another_box_when_unkeyed_boxes_trade_places`), **`ohaYF2`** (hex in the book's number reader): one Qwen run.
4. **`IS9AOD`**: measure the 30 MB per minute a package drag grows beyond file text (`a_long_drag_on_a_package_literal_keeps_a_small_version_each`, release), then decide; plus the residual: a refusal from the run's own prepare still leaves a registered Version (needs `remove_version` in wb-run's workbench). Sonnet.
5. **The Rust suite ran 96 to 100 s in the hook at session end, against its 30 s budget** (15 to 22 s in session 78). Check it quietly first (load was low at the last run); if it holds, find the slow binaries (`cargo test --workspace -- -Z unstable-options --report-time` or per-crate timing) and mark the long ones `#[ignore = "prerelease"]`. Suspects: this session's new tests that build workbenches per case (`up_by_state.rs`, `params_record.rs`, `rev79b_probes.rs`).
6. Ben's M1 pass on the final build; then the v1 release (`scripts/release-wb/`), and Chapter 2.

## Lessons

- **Close a leaf only after its commit's hook passes.** I closed `VJYWgS` and removed qwen79c's worktree while its commit was still running, and the hook failed (a rev79b probe fixture met qwen79c's new W009 rule). The staged squash survived, so nothing was lost, but read the commit's exit line first, as project/README.md's Trap says.
- **Two parallel branches, each green, broke each other twice:** the W009 fixture above, and a test file name both agents chose (`rev79c_probes.rs`). Before squashing a branch that tightens a rule, grep the other branches' fixtures; tell agents to prefix new test files with their own name.
- **A bulk doc rewrite in parallel with code agents costs hand merges.** kit79's and rev79a's 130-file comment rewrites collided with three agents' README rows; each took a scripted, phrase-by-phrase reapply. Next time run a bulk rewrite alone, or before the code agents branch.
- **A reviewer's "the ruling is too broad" is worth a second ruling, not a patch.** The orphan-mark ruling was mine and literal; rev79c showed it gave two outcomes for one act. The state rule that replaced it is simpler and retired two mechanisms.
- **A test race in wb-cli's book tests** (a stub core.wasm written in place, read empty by a parallel test) failed a hook run; fixed in 45136fdc by using the atomic `stub_wasm()`.

## Prerelease at wrap-up

`npm run test:prerelease` at 893eadf6, **exit 0**: prerelease JS 17 pass, 0 fail (was 684 before d974d03d: almost all were the JS kit's own; `test:kit` is gone with it); Rust ignored tests 44 pass, 0 fail (including the new Version byte budget and the CC and key-up log-cost bounds).
