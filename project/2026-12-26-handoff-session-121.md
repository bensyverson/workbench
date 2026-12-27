# Handoff, session 121 (2026-12-26)

Everything is on `main` and pushed. `npm run test:prerelease` on `89ce8dd3` exits 0 in 451 s (js 451, rust 368, doc 23). Nothing is in flight.

## Start here

1. **`0Bw6SG`, before any leg runs:** `wb run`'s `wait` costs the square of its length (3,600 s on a one-second clock: 22 s; 300 s: 0.25 s). The guide's own example ticks each second, so a leg that tests "an hour later" by waiting will think `wb` hung. One Sonnet agent. A lead, not a finding: a note on `pQVZNO` saw `next_instant` scan `pending` twice an instant.
2. **The seven blind legs of the calls-out dogfood** (`CuJ2Jn`): [the design](2026-12-26-calls-out-dogfood-design.md) has the tasks, the checks and what the findings must say. Rebuild first (`scripts/release-wb/build.sh`: `wb help outside` is in the binary), then for `watcher`, `triage` and `currency` on `haiku` and `sonnet`, and `watcher` on `deepseek`: `setup.sh`, `run.sh`, `check.sh` in `scripts/guide-trial/`, sandbox off, a few at a time. One pilot leg first (`watcher haiku`): nobody has run these requests.
3. **Read every FAIL by hand before it counts.** The checker's README says how; `WB_CHECK_KEEP=1` keeps its runs. Judged one way only, so look there first: a first sighting is no change; a reply with a component's state missing is no change; a declined send stays on the list.
4. **With Ben, two live runs**, which block nothing now but close two leaves: `R58u7u` ([Mail desk](https://claude.ai/artifact/RcfkZv7idz2XnKVXDPNRj3): one search, one mail to himself, which dialogs came and in what order) and `r6A3zO` (a local model server and one hosted key; Qwen is still on hold, so ask before using his).
5. After the findings: `jNxuBv` (cancel, time limits, wakes), then `UxtZId` and `AkcSIp` as the findings decide. `puCCez` (typed holes) gets a run of its own. `ekWWMY` is small: A011 for a missing import.

## Landed

| Commit | What |
|---|---|
| `bb752745` | `guide/topics/outside.md` (the guide had said a workbench has no network), three dogfood tasks and the design of their checks |
| `4bfe1b2d` | what the dual review found in the page's fetch (`dy7Hf0`), and `R05ks9`; both leaves closed |
| `89ce8dd3` | the eight checks, run by `check.sh` for a task with an `.outside` marker |

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| A header value past ASCII is refused in every place | a service is found that wants UTF-8 there: `wb run --live` alone could send it |
| A restarted editor core forgets every typed key | being asked again after a crash annoys: keep them by package and path, not by name |
| A write that waits for a key may be shown after one pushed later | an order of writes matters to a Program: queue them behind the key |
| `triage` reads its mail through the connector, not a `Fetch` | a place comes that performs all three kinds of request |
| The requests fix the `text` and the form of the model's answer, and ask for `approve.txt` | the reports say that these led the legs: judge by hand instead |
| The first read's budget went from 8,800 to 9,250 tokens, for one whole checked Program | legs do not read it, or copy it blindly |
| Typed holes stay out of this run | you want one run fewer: they ride along, and the run changes two things |

## Worth knowing

- **Both reviewers found six of the nine faults.** One alone found the double read of `--policy` and suspected the restart case, which was real; the other alone raised the order of writes. A fake DOM whose `showModal` moved no focus had hid the worst one.
- Of the eight checks, two (replay, the same run twice) have no Program that can fail them: they test the kit, not the leg.
- `check.sh`'s filter for the browser's "failed to load resource" has only been tried on lines we wrote.
- The checks' own prerelease file took its builder 271 s by itself, mostly the watcher written on a 300 s clock.
- For half a second after the key's dialog goes, a double click's second press can still toggle a native checkbox or range beneath it.
- The `guideline` worktree is still there, untouched.
