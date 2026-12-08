# Handoff: session 71 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

Session 70's book and guide commits were reviewed (eight defects fixed); `wb run` was designed, ruled by Ben, paper-dogfooded and its first two leaves built (`wb-verbs`, the headless page); packages are imported bare; Ben's cross-type comparison ruling is enforced; Ben ruled the bootstrap forks. **Next: review the two unreviewed commits below, then the `wb run` CLI (`3fqMo7`) and the verb leaves.**

## What landed (c4a6156d..HEAD)

| Commit | What |
|---|---|
| 67f17e87, 96182603 | review of the book (f2c22e92): deep-quote stack overflow, fence refs, fence closer, quoted-heading anchors; `wb bundle --book` checked on the bundle's own host; a Markdown emphasis guard; the `wb run` design |
| da1fb41d | packages imported bare (`use <pkg>`), A090 with a fix; ~340 files rewritten, 33 manifests rehashed |
| db5cbf04 | A012 and A063 tips, a generated pane placed twice refused, `+|`/`-|` refused in gpu slots |
| 82a8d4f8 | a Program's page draws param sliders (shared `slider_row`); the paper dogfood findings |
| 1e828d2f | guide-trial: one binary and guide pinned per trial dir, dream time apart, `check.sh --recheck` |
| 9ca58470 | `wb bench at`: degraded answer in a file that does not parse, gpu findings |
| 92c301d2 | the Bench references stripped of leaf ids, design links, history and Calls for Ben (-20 KB) |
| 63d8e3ef | `crates/wb-verbs`: the one command table (27 verbs, line and `wb:` forms, round-trip, U001 to U013) |
| 15abd99c, aeda0ba7 | reviews of 82a8d4f8 and of da1fb41d/db5cbf04/9ca58470 (empty commits, A090 keyword fix, A012 wording) |
| ac89b1a3 | one owner per gesture base (params vs Controls), a param with unreadable bounds as a field alone, reserved-word package names refused (K002) |
| 1f264fc7 | no comparison across number types (A008 with a fix) or between typed-name values of two types except two reads by one name (A036); bool ordering; IR `CmpNum` retired |
| (last) | `wb_core::headless`: both cores in one process on a virtual clock; print, diagnostics, names, record; text and JSON; the batch rule |

Docs: [wb run design](2026-12-08-wb-run-design.md) (with "Ben's rulings" and the paper-dogfood correction), [paper dogfood findings](2026-12-08-wb-run-paper-dogfood-findings.md), the bootstrap design's fork rulings, a backlog entry for the artifact type.

## Rulings (Ben, this session)

- **Bootstrap forks** (recorded in [the bootstrap design](2026-12-08-wb-bootstrap-design.md), "Forks for Ben"): no skill and no plugin, the `bensyverson/bootstrap` README pattern ("Make me a synth using bensyverson/wb"; the README says curl `SETUP.md` whole, tell the person, wait for OK); Claude.ai uses the CDN loader, no artifact type needed (`c2okgM` parked); a separate hosted public demo page with the agent on the visitor's own key (`DvQsZm`); the guide does not direct people to the in-page agent but may put suggested questions on the page as `ask` buttons; versions pinned. The Claude.ai probe is `VWtpYA`.
- **`wb run` taste calls**: G2 words grammar; a failed command exits 1 and scripts follow the house batch rule (cli-design.md: assertions go on, a failed act cascades); text plus `--json`; `.fit` and `.px(n)` suffice for "must fit".

## Decisions made by the main thread (for Ben to check)

- **Typed-name comparison (cmp71)**: refuse, except two reads by one unchanging name (provably one type); a run-time trap was passed over. Pick the trap if every comparison should be accepted and stop only on an actual mix.
- **Gesture base**: one owner at a time; a second gesture commits the first (as the browser does on blur).
- **Reserved-word package names**: refused in the manifest, so one import spelling stays.
- **`+|`/`-|` in gpu slots**: refused (R002), not a clamp form.
- **Program-page sliders**: shared code with the workbench page.
- **wb run calls not put to Ben**: `expect` in the shared set, an `.svg` shot, `wb play` stays while `--input` retires.
- **Guide trial judge**: Program-only judge with a rubric version (`GpqELv`), not built.
- **A played param not reaching views** (`Pwfq8T`): merited, ~30 lines over `Program::new_with_params`; probe the wire case first.

## Review first

**Unreviewed: 1f264fc7 (cross-type comparison: bench-check compare.rs, the typed-name exception's `name_reads`, bench-rt and bench-lir equality and ordering, `CmpNum` retired) and the headless page commit (wb-core/src/headless/, live/query.rs, live_bench/query.rs, 2,574 lines).** The comparison rule is fail-closed both ways (a valid program refused; a mixed comparison let through). The headless page's risks: a request kind relay.js handles and host.rs misses (a run that never settles), the audio clock, the batch rule's cascade.

## Next, in order

1. Review the two commits above.
2. `wb run` leaves under `QhbqGq`: `3fqMo7` (CLI), then in parallel `Fl5SWS` (book verbs, `set` at T), `Qbg9Gf` (gestures, `expect`), `uIN1DL` (audio with pitch, shots), `MkqxVX` (layouts); then `ddF8J6` (`--book`), `Y8GmX9`, `o6ByIY`, the live dogfood `8m9cs5`. `RlenCK` (page vs wb play at open) and `poT0Vw` (shared routing) are its follow-ups.
3. `Pwfq8T` (played params reach views), `3DurQH` (book review leftovers), `GpqELv` (judge), then the arm A rerun.
4. The book's second half (`AdtNby`) and `ypfWEI`; `VWtpYA` (Claude.ai probe, needs Ben).

## Open

- **Hook timing**: `cargo test` 89 to 110 s per commit with 3 to 7 agents building; over the 30 s budget at load.
- **Prerelease at wrap-up**: see the result appended below.

## Prerelease at wrap-up (after 04740294)

`npm run test:prerelease`: test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 (710 pass); Rust ignored tests: 2 failed, both review probes filed for `3DurQH` but not named `red_probe_` (the suite skips only that prefix). Renamed in the handoff's commit; `cargo test --workspace -- --ignored --skip red_probe_` then passes. A first run failed wholesale because the headless page's squash had not compiled against ac89b1a3 (a slider range made optional) and its hook failure went unseen; fixed and recommitted as 04740294, and a Trap added to project/README.md.
