# Handoff, session 120 (2026-12-22)

Everything is on `main` and pushed. `npm run test:prerelease` on `6a635c1f`: js 563 s and doc 31 s passed; rust (405 s) passed but for one of 106, `transport::a_child_that_does_not_end_is_stopped`, which still named the error a time limit had before `302d7005`. The test is corrected and passes by itself; the whole suite was not run again. Nothing is in flight.

> **Added 2026-12-22, after the handoff:** a talk with Ben about Blood, Rust, Rattle and Swift. No code changed, and the order below stands. New leaves: `UxtZId` (request groups), `Ehivxg` (declared rules and `wb fuzz`), `puCCez` (typed holes), `szrDQk` (dropped results), `ov2Uow` (the guarantees page), `wJ9EEd` (which package wants access), `AkcSIp` (typed JSON), `JHPlmb` (hostile input), `Fr35pB` (a study of the nearest languages). `CuJ2Jn`, `jNxuBv` and `pQVZNO` gained criteria and notes: read them before starting any of the three. These edits (this file, the backlog, the `job` log) are uncommitted and go in with the next code commit.

## Start here

1. **One dual review of the plain page's fetch** (`dy7Hf0`, `88bdacd5`), two Sonnet seats, against "What must never happen" in [its design](2026-12-22-page-fetch-slice-design.md). It is built and green, and nobody but its author and the integrator has read it. Point them at: every way a person opens a file (does each forget that name's keys?), what a view or a book link can do while the dialog is up, and focus. Then close the leaf.
2. **A quick look at the fixes in `6a635c1f`**, in the same brief: the judgment of a tool call moved into `SessionRun`, and `wb run` now opens the page twice where a server is live. The integrator read it whole; no fresh reader has.
3. **With Ben, the live run of tool calls** (`R58u7u`): [Mail desk](https://claude.ai/artifact/RcfkZv7idz2XnKVXDPNRj3), one search and one mail to himself. Record which dialogs came, and in what order.
4. **With Ben, the live run of a model** (`r6A3zO`, its last criterion): a local model server and one hosted key.
5. Then `CuJ2Jn`, the first dogfood of stage 8a: the guide's topic page has `--live server:` and the page's fetch to teach as well, and mentions neither yet.
6. `R05ks9` (new): a page's memory of what it sent says "already sent" wrongly in two cases.
7. A model on a plain page is the natural next slice outside Claude: the typed key it needs now exists. `pQVZNO`, `ApoLVo`, `yCjs5e`, `9H3fyr`, `UJIVsO`, as before.

## Landed

| Commit | What |
|---|---|
| `e30e3fba` | the design of the plain page's fetch, from a probe of Brave 159 |
| `89a71475` | `wb run --live server:<name>`: tools called for real (`MoXT4z`, closed) |
| `302d7005` | what the dual review found in the protocol half and in reading models' replies |
| `88bdacd5` | a plain page performs a Program's fetch, with a typed key |
| `6a635c1f` | what the dual review and real servers found in the run half |

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| A page calls the origins it was opened with and asks for no grant; edits and writes are still held | people open strangers' files in their own page: a card, once for a file |
| A typed key lasts until the page closes | a dashboard with a key is opened daily: *Keep it in this browser*, with a warning |
| A redirect on a page is `.failed` | a service that answers with one is wanted |
| Losing part of an answer is as bad as showing reasoning, so `messages` cuts only a leading think block that closes | a local server of that format is seen to show reasoning |
| An interrupted `wb` ends no remote session and says so; no signal handler | `wb job` runs under a supervisor |

## Worth knowing

- **Both reviewers found the one serious fault apart from each other**: a `.reads` the server does not vouch for left before the kept values were stored. Two of the other faults were found by one seat only, and one (a server that answers a forgotten session with 400) by neither: only a real server showed it.
- **Real servers**, by the integrator, on this machine: the note on `MoXT4z` has the list and the results. The scripts were throwaway.
- The key's dialog opens over the approval dialog when both wait. It works; whether the write should wait its turn is open.
- `target/tmp` in the main checkout grows faster than its pruner keeps up (12 GB of it was finished runs' folders). Removing `<tag>-<pid>` folders idle for 30 minutes is the pruner's own rule, and safe by hand.
- One flaky test, once, under load: `run_live::a_queued_respond_comes_before_the_network_and_the_network_before_a_row`.
- Qwen is still on hold. The `guideline` worktree is still there, untouched.
