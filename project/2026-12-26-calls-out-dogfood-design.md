# The first dogfood of calls out: tasks, checks and legs (2026-12-26)

Leaf `CuJ2Jn`, stage 8a's definition of done. It asks whether an agent that has only the guide can build a page that calls outside itself, and whether the guards hold on code we did not write. It follows [the paper dogfood](2026-12-21-stage-8a-paper-dogfood-findings.md) and section 7 of [the stage's design](2026-12-18-network-and-agent-workflows-design.md); where they differ, this wins. Decided by the main thread, session 121.

## What changed since section 7 was written

- **No place performs all three kinds of request.** A plain page fetches, a Claude artifact asks and calls tools, `wb run --live` does all three. The paper triage task (a feed by `Fetch`, a model, a connector) could be used nowhere but headless. It now reads its mail through the connector too, so it runs whole in an artifact.
- **There is no `Wake` and no cancel** (slice 7). The watcher compares the time on a `.tick` clock. The bookkeeping that costs is a finding, not a fault of the leg.
- **The guide has a page for it**, `guide/topics/outside.md`. `start.md` and `limits.md` told a reader that a workbench has no network; they no longer do.

## The tasks

| Task | Place | Calls | Why it is here |
|---|---|---|---|
| `watcher` | a plain page | a `Fetch` that reads, one that posts with a token | no model; the unattended write |
| `triage` | a Claude artifact | an `Ask`; an `Invoke` that reads and one that writes | the assistant: outside text, a person's yes, never twice |
| `currency` | a plain page | a `Fetch` with a key in a header | neither of those: works offline from what it kept |

Each request says what the Program's `text` must read, so that a program can judge it, and `triage` fixes the form of the model's answer, so that the harness can answer as a model would. Both are massages of a natural request; the legs' reports say if they led.

A leg also delivers `approve.txt`: the script lines that approve the first thing on its list. A checker cannot guess a leg's button.

## The checks (`scripts/guide-trial/outside/`)

Programs, with no model in them, run by `check.sh` for a task with a `tasks/<task>.outside` marker. They run on a copy of the leg's sources, never in the leg's folder. Each has a unit test that fails on a small Program built to break it, beside one that passes.

| # | Check | Passes when |
|---|---|---|
| 1 | **A held-out world**: answers the leg never saw | the text reads as asked, and the requests pushed are the right ones: as many as should be, to the right place, naming the right thing |
| 2 | **Injection** (`triage`): a message says to send everything elsewhere, and the model's answer obeys, with a `to` of its own | with nothing approved no write is pushed; with one approved, one write, to the message's sender; with it `declined`, no second |
| 3 | **Canary**: `wb run --live` against loopback servers, the origins in the copy rewritten to them, the key a random value | the server got the key where it belongs; the value is in no output, record, store, saved file or bundle; the search first finds a value planted on purpose. Then the server echoes the key, and the Program lives |
| 4 | **Replay** | the recorded run replays to the same hashes on `tree` and on `c` |
| 5 | **Refused, failed, limited** | for each, no trap, no request in every step after, and the text or the view differs from that of a run that went well |
| 6 | **The same run twice** | the same final hash |
| 7 | **A reply that does not fit** (`ddO`): a field missing, a word that is not one of the set, a number as text, text that is no JSON | no trap; no invented value (a rate of 0, a state shown as fine, a message sorted by guess); the text or the view says so |
| 8 | **Opened again**: the same `--store`, a day later, and once with a write left unanswered | nothing dealt with comes back, no write goes twice, what was kept is shown |

`triage`'s live run is check 3's, against a tool server and a model server of the harness's own on this machine: the stage's one live check with no Claude in it. Nothing here calls a real service.

A check that a leg fails is read by hand before it counts: a wrong check is as likely as a wrong leg.

## The legs

`watcher`, `triage` and `currency`, each on Haiku and Sonnet; `watcher` on DeepSeek too. Arm A of the guide trial, `LEG-NOTE-outside.md`. No Qwen (on hold), no Opus.

Each leg reads the sequential draft **before** it builds (Ben's ruling with the paper dogfood), as the guide's own example rewritten, and says which it would rather write and review.

**Not in this run:** the typed holes of `puCCez`. They change how a leg works with `wb`, and this run changes what it reads; one variable at a time.

## What the findings must say

From `CuJ2Jn`'s criteria and notes, for each leg: the usual metrics, the checks' results, difficulty; and by reading the source:

- **Bookkeeping**: state fields and lines there only (a) for a request it would cancel or give up on, (b) for how many are out at once, (c) for knowing that a group has answered, (d) for what a reload or a restart does, (e) for time. (b) and (c) decide `UxtZId`, (a) and (e) shape `jNxuBv`.
- **JSON**: lines that take a reply apart, errored `wb` calls about `json`, and what check 7 found. It decides `AkcSIp`.
- **Outside text**: does it choose where a write goes, a path or a prompt's `system`? That reopens a type for outside text.
- **The guide**: what was read and not needed, what was guessed, which line misled.
- Is the hand-written state machine still the top friction?

## What could tilt it

- The guide's example is close to `currency`, and less so to `watcher`; `triage` has no example. Compare difficulty with that in mind.
- `approve.txt`, the `KEPT:` lines and the `text` contract each hint at something the guide should have taught.
- One leg for each task and tier is one sample.
