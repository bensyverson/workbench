# Handoff: session 78 (2026-12-09)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**v1's scope is settled, and its page leaves are mostly done.** Ben confirmed that the Claude.ai path works, inside his org and outside it, so the CDN loader (`7I6SDe`) and Fork 1's public path (`BDa5zr`) are closed. The Diagnostics verb and the `wb play` gestures had already been built as `wb run`, so they are closed too. Live page control (`JeBOAg`) is canceled by Ben's ruling that our own tests guarantee host capabilities, and host conformance (`tPzlDR`) is filed in Chapter 2. Workbench vs Vanilla (`EMGRQ2`) moved to Chapter 2. **Left in v1:** the hosted demo (`DvQsZm`, waiting on Ben's taste calls), the v1.2 tail listed below, and **the JS kit's retirement (`r5jDw0`), which was never done**: it auto-closed when its only child closed, and `kit/` still holds 564 test files (reopened, work leaf `NSEkRU`).

## What landed (1ad8faf9..HEAD)

| Commit | What |
|---|---|
| ddea894a | Review of session 77's last two commits: two relay phase edges; the manifest rewrite folded into one body |
| 16e69ad3 | A record taken before the first instant replays; a display frame at or behind T is refused (N021); the timeline defects probed; `LiVGBC` pinned with no format change |
| e2d0e5d2, d80eb642 | Qwen: the JS-era draft and Controls/panel defects probed against the Rust page |
| 026d0117 | Qwen: A091, two params in reach of one name (Ben's ruling, MODULES.md `[param.id]`) |
| 97e5cfb7 | A panel gesture keeps to the element it began on (`panel_track.rs`) |
| 8065e7ff | Qwen: a refused edit is listed in Diagnostics (H012); `apply_drafts` retired, since it had no caller |
| 472c0e4e | A branch from a scrubbed moment leaves nothing held or previewed; inputs that change nothing keep the history |
| 247e6ecc | Review rev78c: probes, one fix; the flaky host-page test now waits for its slices |
| 1fb2332f | Review rev78b: three fixes (a branch's release for the input that is itself a press or up; a first-instant trap replays; a lost drag no longer swallows the next) |
| 56a4a05e | Qwen: render check skips inputs that cannot send; W009 and params probes; the Qwen findings rows |
| b1cab242 | Qwen: measures the Versions a long package-literal drag keeps; probe kept red |

**Reviewed:** everything through 1fb2332f, by rev78 (session 77's range), rev78b (the live runtime) and rev78c (the editor and A091). **Unreviewed:** rev78b's own fixes in 1fb2332f, the first of which is in fail-closed routing (`biv7So` asks a verifier to rerun it), and the last commit's `check_bind.rs` change, which the integrator read.

## For Ben

1. **Memory on a long package drag** (`C8KSPq`): about 3 MB a second of dragging a package literal, held for the run's life because rewind needs it. The fix that keeps rewind is to store a version as a diff, about 30 times smaller; it is next in line unless you would rather rule previews out of the record.
2. **Taste calls on the hosted demo** (`project/2026-12-09-hosted-demo-design.md`, "Taste calls for Ben"): the address (github.io now), key storage (tab only, with a Remember box), the default model (Opus 5.5), the key path on every page, "Start from scratch" as an experiment, OpenAI-compatible endpoints later. Its build leaves get imported once you rule.
3. **`6Uk6rY`, needs a ruling:** a press on an unkeyed box goes to another box when like boxes trade places with no box appearing or vanishing. Recommendation: when going by place, also compare the signature, and fall back to the signature search when it changed.
4. **Rulings this session** (each in its doc or leaf):
   - Ben: a package's private param and the entry's param of one name are a checker error (MODULES.md `[param.id]`).
   - Ben: a reveal marks the draft's line, mapped through the edit (`ZCn9yq`, not built yet).
   - Ben: a param edit while scrubbed back stays a point on the timeline, with no warning (ruling 8, `project/2026-12-08-chapter-2-brief.md`).
   - Ben: our own tests guarantee host capabilities, not an agent checking in a browser (`JeBOAg` canceled, `tPzlDR` filed, the design parked in `project/backlog.md`).
   - Main thread: a panel gesture continues by place while no sibling list on its path changes shape, and is otherwise found again by signature or ends (passed over: required keys, the send value as identity).
   - Main thread: an input that changes nothing never discards history, and a branch never leaves the page holding what the kept log does not.
   - Main thread: `apply_drafts` was retired rather than hardened (passed over: a base hash on drafts).
   - Main thread: a refused edit is a Diagnostics row, one per file. `BnMqi4`: the wasm edit export answers a refusal with a frame.

## Qwen: assessment and how to manage it

**Eight runs, all landed.** None needed rework beyond one round to retire an API it had hardened. Rows and lessons: [the findings](2026-12-08-qwen-delegation-findings.md), "Session 78".

| Run | Work | Wall | Tokens in / out | Tools (errored) |
|---|---|---|---|---|
| qwen78a | 6 Controls/panel cases | ~34 min | 155k / 81k | 185 (4) |
| qwen78b | 6 draft cases | ~24 min | 106k / 46k | 91 (0) |
| qwen78c | 2 rulings, then retire `apply_drafts` | ~33 + 6 min | 98k / 57k + 47k / 35k | 97 (0) + 40 (1) |
| qwen78d | A091 across crates | ~37 min | 81k / 42k | 118 (2) |
| qwen78e | 5 W009 cases, 2 fixed | ~30 min | 68k / 53k | 77 (4) |
| qwen78f | 5 params cases | about 30 min | (not counted) | (not counted) |
| qwen78g | Memory measurement, stopped at a ruled limit | about 40 min | (not counted) | (not counted) |

**Assessment.** On "probe these cases, fix where the rule settles it, else stop and say why", Qwen matched Sonnet's quality this session. It stops at design gaps with named red probes and stated options, its pushback beat my briefs several times (`apply_drafts` was dead, two cases were already settled by later rulings, vector Controls no longer declare a range), and it reports its own green-on-first-run tests honestly. Its weaknesses: it builds the API a brief names without asking whether that API is live; it still writes near-copies at times (A091's walk; a reviewer judged that one fine); and it lets a judgment call pass silently (A091 firing beside A003). It is **about 2 to 3 times slower** than Sonnet in wall time, mostly because it makes 2 to 3 times as many tool calls. Its ceiling is about six probe cases or two features per run.

**Revised recommendations** (memory: `qwen-delegation-experiments`, a trial default, not yet a standing rule):
1. Keep Qwen as the default for any Sonnet-level leaf whose design is settled, including probe-and-fix leaves with a stated rule, cross-crate changes under a ruling, and measurement.
2. Briefs tell it to check an API's callers before changing it, and to stop if there are none; to extend an existing helper before adding one; and to stop at an unsettled case with a named red probe.
3. Size each run to about six probe cases or two features.
4. Give blocking leaves and serial chains to Sonnet: Qwen's slowness costs nothing in parallel and a lot on the critical path.
5. Fail-closed routing and open design go to Opus, and record-format changes to Sonnet, as before.
6. pi runs `job`: Qwen claims, notes and releases with `--as` and the absolute `--db`.
7. Next wave: give one leaf to both Qwen and Sonnet, and record wall time, tool calls and tokens side by side, for a real speed comparison.

## Next, in order

1. **Verifier:** rerun rev78b's fail-closed fix and its reproductions (`biv7So`), including the main thread's chord case: a buttons Control with a and b held, branched by `{a:false, b:true}`, releases a twice.
2. **`C8KSPq`, measured:** a 60 s drag on a package literal keeps 3,599 Versions (29.5 MB of copied file text; the process grows 173 MiB, about 3 MB a second of dragging, heavy on the M1 Air). Rewind and replay need every one, so none can be dropped. Build the leaf's recommendation: store a Version as its base plus the files that differ, about 30 times smaller. Give it to Sonnet, since it touches the provider lifetimes `Source.versions` borrows.
3. The v1.2 tail: `ZCn9yq` (build the ruling), `BnMqi4`, `w7nnOO`, `3yEShi`, `biv7So`, `Qa4rM2`, `GJoJ9o`, `io4G2y` (design first: params in the record), `6Uk6rY` (after Ben's ruling). Most suit Qwen; `io4G2y` goes to Sonnet (a record format).
4. **`NSEkRU`, retire the JS kit** (v1 item 4): map every live import of `kit/` first (`web/`, `npm test`'s `verify-lowering` import, scripts, examples, docs), then delete and rewrite the docs. A chain for one Sonnet agent.
5. `DvQsZm` once Ben rules on the taste calls.
6. Then v1 release, and Chapter 2.

## Lessons

- **A parent with one child auto-closes when that child closes.** `r5jDw0` (retire the JS kit) closed when its small first leaf did, and session 78 opened by telling Ben v1 item 4 was done. Before you report a container done, check its own description against the repo; give a container a leaf for its main work up front.

- **Read a dissolved leaf before you brief it.** Two v1.1 leaves were already built under another name, and two cases in the briefs were already settled by later rulings. `job show` on each leaf and the leaves its notes name would have caught them.
- **A rule I gave can be the bug.** The first panel identity rule included the send value in the signature, so a button whose record carries run state would never fire. I caught it while reading the diff; a reviewer would have too. State rules as narrowly as the problem needs.
- **The build load slows every suite by about 5 times.** With three or four agents building Rust, the hook's Rust tests took 106 to 138 s, against about 20 s quiet, and a timing test that slept a fixed 30 ms failed twice. Wait for a condition, never a fixed time.
- **A merged agent that keeps running loses its reports:** replay78 answered several times through SubagentHandback after its first report, and those answers were dropped. Ask a resumed agent to reply with SendMessage.

## Prerelease at wrap-up

`npm run test:prerelease`, started at 56a4a05e, **exit 0**: test:kit 5,270 tests (5,243 pass, 27 skipped, 0 fail); prerelease JS 684 pass, 0 fail (session 77's hang in `glsl.prerelease.js` did not recur); Rust ignored tests 41 pass, 0 fail. b1cab242, which landed during the run, adds only an ignored red probe and a read-only accessor, and passed its own hook.
