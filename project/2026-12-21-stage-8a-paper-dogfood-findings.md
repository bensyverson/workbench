# Stage 8a paper dogfood: findings (2026-12-21)

Leaf `feVhCF`. Four blind legs wrote one workflow each against a draft of the calls-out half of `host` ([the design](2026-12-18-network-and-agent-workflows-design.md), sections 3 to 7), before anything is built. The draft, the leg kit and the legs' files are [`scripts/outside-draft/`](../scripts/outside-draft/README.md). Process: [dogfooding.md](dogfooding.md). **Measured** below means a tool printed it or I read it in a file; **inferred** is my reading; a **leg says** is the leg's own claim, not rechecked.

## Headline

**The request-and-outcome shape held. Starting, repeating and surviving a restart did not.** All four legs made Programs that pass the check, rated it 2 to 4 out of 5, and put every destination in a top-level `let` with no secret written anywhere. **None could take its first step by design**: each invented a start (a 1 s tick, a 0.1 s tick, a 1 s tick, a button). Then each built its own bookkeeping for timers, stale answers and reloads. Three legs would rather **write** the sequential syntax; all four would rather **review** the state machine, or are unsure the sequential one is safe to review.

Separately, **one shape in the design does not compile**: `endpoint("…", auth: …, limit: …)` is refused, because a Bench function takes its arguments by position (A012, measured while drafting). The draft used record constructors (`Endpoint(origin: …, auth: …, limit: …)`), and no leg stumbled on them.

## The legs

`claude -p`, one each, in the sandbox `guide-trial` uses, no network, kit docs assembled by `release-wb/assemble.sh`, `wb` a debug build of `e7820ad6`. Qwen was unavailable, so three Sonnet and one Haiku. The watcher went to two tiers.

| Leg | Program lines | Tokens in / out | `wb` calls ok / errored | `./check.sh` runs ok / errored | Wall | Difficulty | `GUESS` / `STRAIN` lines |
|---|---|---|---|---|---|---|---|
| watcher, Haiku | 216 | 2,436,090 / 68,548 | 3 / 1 | 3 / 1 | 320 s | 4 | 8 / 4 |
| watcher, Sonnet | 346 | 1,173,477 / 19,195 | 3 / 2 | 3 / 0 | 139 s | 2 | 7 / 2 |
| triage, Sonnet | 506 | 1,989,193 / 29,899 | 3 / 5 | 7 / 1 | 207 s | 3 | 3 / 4 |
| currency, Sonnet | 297 | 1,857,429 / 29,086 | 9 / 1 | 5 / 1 | 209 s | 2 | 4 / 1 |

Tokens and `wb` calls: `node scripts/guide-trial/metrics.js <leg>.run/transcript.jsonl --json` (input includes cache reads). `./check.sh` runs counted from the transcripts' Bash results. Marks: `grep -c` over `program.bench`. No massage: all four pass `check.js` as delivered (rerun from the copies in `legs/`).

**By hand** (inferred; nothing runs these Programs):

- **Watcher, Haiku.** Sound, but it watches nothing until a person presses Check once; after that the kept timer carries it. One approval dialog per changed component. A lost timer would leave its persisted `armed` flag set for good.
- **Watcher, Sonnet.** The most careful: batches a check's changes into one message, numbers each chain of checks so an old timer is ignored, never resends without a click. A post still waiting at the approval dialog when the page closes comes back "may have arrived" though nothing was sent.
- **Triage, Sonnet.** The recipient comes from the feed's sender, never from the model, and the injected newsletter gets an empty draft that cannot be approved. Its persisted `pending` list is only as safe as the order of the store write and the send, which no page states.
- **Currency, Sonnet.** Correct on reading. Decides "is it due" from the time alone, so its `Wake` does nothing its tick does not; it says it kept the `Wake` because `check.sh` requires one (a tilt of mine). It also ran its own state machine on a renamed copy with `wb bench play`.

## The state machine, in the legs' words

> "The hardest part was the life cycle around it: getting a first step, and not ending up with two chains of five-minute checks after a restart, since a `Wake` outlives its run." (watcher, Sonnet)

> "a `Woke` timer had to be re-armed without ever leaving two timers running." (watcher, Haiku)

> "If the timer was lost instead, `armed` stays true, and a click cannot set a new one, so polling stops for good." (watcher, Haiku)

> "The hardest part was not losing or repeating a send across a reload: deciding what to `persist`, and when." (triage, Sonnet)

> "The hardest part was deciding what a restart does to 'once a day': which fields to keep, and how a timer, a tick and a late 'interrupted' outcome combine without fetching twice or never." (currency, Sonnet)

State added only to remember where it was (leg-reported): `started`, `checking`, `chain`, `batches`, `Change.post` (watcher, Sonnet); `armed` (watcher, Haiku); `started`, `fetching`, each card's `status`, `open`, `pending` (triage); `pending`, `nextMs`, `wakeMs`, `problem`, `timer` (currency). **Inferred:** the cost is not the `match` on outcomes, which nobody complained of beyond its repetition. It is timers, restarts and late answers.

## What the legs wanted, and the options

### 1. Take a first step with no person (4 of 4)

`init` cannot push, and `.demand` steps only on input. The design did not notice this.

Options: (a) `init` returns requests; (b) a `Started` input, found by its type as `WallTime` is, logged once per run; (c) a `.demand` Program that takes `Woke` or an outcome gets one step after the kept values are read; (d) a kept or `after: 0` wake delivered at start (still needs a first push); (e) document the tick. **Recommend (b).** It is visible in `step`, replays from the log, changes no existing Program, and serves a server's start too. (a) changes `init`'s type for every language; (c) changes what an existing `.demand` Program does.

### 2. One timer per purpose, not a pile (3 of 4)

Options: (a) a `Wake` with the same `tag` replaces the pending one, and `Wake(cancel)` or an empty `after` removes it; (b) a repeating `Wake(every:)` the place owns; (c) leave it, with a recipe; (d) kept wakes die with their run unless marked durable. **Recommend (a).** It removed `chain` and `wakeMs` in the legs' own estimate, and needs no new type. Say also that a kept wake is stored with the values and is never "interrupted".

### 3. Say what `limit:` counts over (4 of 4 unsure or straining)

"`perRun` of what, for a page left open for weeks?" Triage also could not tell whether `perMinute` delays or refuses. Options: (a) replace `perRun` with `perHour` and `perDay`; (b) keep `perRun` and define it; (c) add `perDay` beside it. **Recommend (a)**, plus one sentence that a request past a limit is refused at once, never queued. A run is not a unit a person approving a card can reason about.

### 4. Writes and reloads (triage, watcher Sonnet)

- **The store before the send.** `[host.persist]` coalesces writes; `[host.effect-when]` performs requests after the instant. Nothing orders them (measured: neither rule says). Options: (a) the host writes the waiting kept values before it performs any write request; (b) the host keeps unanswered writes itself and answers them after a reload; (c) a `Saved`-like "stored" outcome the Program waits on. **Recommend (a)**: one sentence in the host, nothing in the Program.
- **Never performed is not interrupted.** A write held for approval when the run is lost was not sent. **Recommend** `.refused(why: .declined)` for it, `.failed(why: "interrupted")` only for one that left the machine.
- **Two approvals.** Triage: "I wanted my Approve, which shows the whole payload, to be the one yes." Options: (a) keep both, the host's dialog stays; (b) let a declared view stand for the dialog (undoes the guard: the Program draws it); (c) keep both and rely on "allow for the rest of the run". **Recommend (c)**, the working default (3c). Ben may want to hear that a blind agent felt the friction.

### 5. An unattended write needs a written policy (watcher, both)

Both say the watcher "does not notify the team by itself out of the box", and no page says what a policy looks like. **Recommend** specifying the policy file before slice 3, with the watcher's one standing POST as its test case.

### 6. Tell outcomes on one port apart (watcher Haiku, strongly)

"A typo sends a status answer to the chat branch, and no check can see it." Options: (a) keep `tag`, say so; (b) a typed tag (the request generic over the author's enum); (c) one output per destination; (d) a shared `request` accessor on an outcome union. **Recommend (a) for slice 1.** One leg of four strained; (b) and (c) change the effect kind for it. Revisit at slice 5.

### 7. The simulator

Leg says: rows cannot match a `tag` or words of an invoke's input, so two rows work only by order (triage, Haiku); no `wake` row, so a refused timer is untestable (watcher Sonnet, currency); unstated whether `path` includes the query, and when an answer arrives (currency); no way to reload a run in a script (triage); a tool's own error could be `.failed` or `.done` (triage). All four response files passed the shape check. **Recommend** fixing each in the text of `[host.responses]` and `[host.headless]` before slice 1; a `reload` verb with slice 3.

## Where the draft misled

- **`[host.interrupted]` contradicts HOST.md `[host.outcome]`** ("never answered"), which the legs also read. Intended by the design; slice 1 must change the HOST.md sentence.
- **A072.** `check.sh` accepts it, but `wb run`, `play` and `preview` refuse a Program with two outcome unions (measured, legs). An artifact of the paper draft, which declares ordinary unions; the built rows are exempt by `[host.outcome-port]`. Slice 1 must check that the exemption holds for every outcome pair, the new with the old.
- **`[host.headless]`** says every unanswered request is refused and also that a wake fires with time; a wake takes no row. Say that `Wake` is the exception.
- **`[host.secret]`** says a secret goes in `auth:` "and nowhere else"; Haiku read its own top-level `let <token>: Secret` as breaking that.
- **`[host.responses]` and `[host.headless]` read as built** (`--responses` is no flag).
- **Kit docs, not the draft** (leg says): `json`'s function types are not stated (3 of 4 guessed; currency took 4 A007s); `export builder` is refused (A054) in a one-file Program though a guide page shows it; a union port cannot be a Control's name and only VIEWS.md says so; no `remove` for a list value.
- **Not used:** `ask(<model>, <prompt>, <tag>)`; the one leg that asks wrote `Ask(…)`. Three used `get(…)`.

## 3d: a type for outside text

*Evidence only. Ben's to rule.*

| For | Against |
|---|---|
| Haiku would rather write it: 2 `trust` calls, and they list exactly where vendor words reach the team chat | All three Sonnet legs would rather write plain `String` for their Program |
| Currency: looking for what to `trust` made it notice it was persisting the service's strings at any length, and it fixed that (the type would not itself have) | All four say it would have caught no bug |
| Two legs say they would want it where outside text goes into a prompt, a tool input or a path | Triage does put it into a prompt and a tool input, and still prefers `String`: "the `trust` list would repeat the data flow" (about 8 calls) |
| | Watcher Sonnet: one helper makes one `why` cover four uses, so the list is "short and vague" |
| | A gap in the draft itself: no empty `Outside` for `?? ""`, and interpolation is banned |

Trust calls (leg estimates): 1, 2, 3, about 8. **What the legs did not test:** none wrote code with the type, and none was asked to review another's. **Inferred, and relevant either way:** the closed set of destinations does not close a mail tool's `to`, which is run-time text. Here it came from the feed's sender; a Program taking it from the model's answer would have only the approval dialog between an injected message and a send. The design's section 4 should say that the guard covers which tool, not its arguments.

## 4b: sequential syntax

*Evidence only. Ben's to rule.*

| Leg | Lines, state machine vs sequential (leg's own count, not like for like) | Removed | Hid or had to invent | Would write | Would review |
|---|---|---|---|---|---|
| watcher, Sonnet | about 150 vs about 110 | `checking`, `chain`, tags, the outcome loop | restart, `loop`, `now()`, a task with an argument, waiting for a timer or a click | sequential | state machine |
| watcher, Haiku | 106 vs about 75 | `armed`, the tag string, the shared port | what a waiting task does across a reload | sequential | state machine |
| triage, Sonnet | 203 vs about 140 | routing by tag, `fetching`, three outcome loops | concurrency (drafts one at a time; one task blocks every other click), an interrupted send has no task, sharing an input with `step` | state machine | state machine |
| currency, Sonnet | 47 vs 42 | `pending`, stale tags, `wakeMs` | `await until`, dropped stale answers, clock set back | sequential | state machine |

| For | Against |
|---|---|
| Every leg's bookkeeping for "where am I" disappears | No leg's sequential version could say what survives a reload, the hardest part of all four Programs |
| Three would rather write it | All four would rather review the state machine |
| Reads "the way the task was described" (watcher, Haiku) | Every leg invented constructs: `loop` or `while`, a wait for two things, many tasks of one name |
| | For the triage assistant, the most agent-like workload, it saves least where it matters: approvals in parallel |

**Inferred:** items 1 and 2 above remove most of the bookkeeping the sequential versions removed, at no language cost, and no leg saw the state machine with them in place. The sequential files are unchecked, so their line counts flatter them.

## Names that would not serve an inbound request

For the little server Ben wants later (part 8c, wanted and not scheduled). The sketch is [the appendix](../scripts/outside-draft/APPENDIX-INBOUND.md), which the legs did not get. `Method`, `Header`, `Query`, `status`, `Refusal` and `Blob` serve both ways.

| Draft name or field | Why it fits only a caller | Proposed change before slice 1 |
|---|---|---|
| `Fetch` | it is the act of calling | keep it for outbound; call nothing outbound `Request` |
| `Fetch`'s `method`, `path`, `query`, `headers`, `body`, inline | an inbound request repeats all five | one shared record, or at least the same field names and types |
| `Fetch.body: String` against `Response.body: Blob` | an inbound body may not be text | a received body is a `Blob`; a body the Program makes is `Bytes`, in `Fetch` and in a reply alike |
| `Response { …, body: Blob }` | a Program cannot make a `Blob` (A100), so a server cannot build one | keep `Response` for received; the reply takes the made body |
| header caps 16 out, 32 in | two caps for one thing | one |
| `Fetch.want` | which headers to keep is said on a request we make | the listener says it, with the same name |
| `Endpoint` | a server listens on an address and requires things of callers | a separate listener constant |
| `auth:` as the only home of a secret | a server compares an inbound key it never reads | word the rule "a secret is used by the host, never read" |
| `Limit.perRun` | meaningless for a long-lived server | item 3 removes it |
| capability `host.net <origin>` | names outbound only | `host.net.call`, so listening is a second scope |
| pairing rule (A098) | an inbound request answers no push | state the rule for requests the Program pushes |

`Fetch.to`, `tag` and `--responses` are caller-only and fine as they are.

## Changes to make to the draft before slice 1

| # | Change | Evidence |
|---|---|---|
| 1 | Spell destinations as record constructors; drop labeled `endpoint(…)` from the design and `ask(…)` from the package | A012 while drafting; four legs used constructors; `ask` unused |
| 2 | A `Started` input (item 1) | all four legs invented a start |
| 3 | `Wake` with the same tag replaces; a way to cancel; a kept wake is never interrupted; `after` accepts a plain number (say so) | watcher Sonnet's `chain`, currency's `wakeMs`, Haiku's `armed` and guess |
| 4 | Limits per hour and day instead of per run; past a limit refuses at once | four legs on `limit:` |
| 5 | Kept values are written before a write request is performed; a held write that never left is `.declined`; say the order of kept values, `Started`, interrupted outcomes and due wakes | triage's `pending`, watcher Sonnet's post, currency's ordering question |
| 6 | Specify the policy file before slice 3 | both watchers |
| 7 | `[host.responses]`, `[host.headless]`: what a row matches (`tag`, path without query, words of an invoke's input), when an answer arrives, `wake` rows, how a tool's error arrives | items in "The simulator" |
| 8 | Word `[host.secret]` so a top-level `let` of a secret is plainly allowed, or refused | watcher Haiku |
| 9 | One body type rule and one header cap; scope `host.net.call` | the inbound table |
| 10 | Guide pages with slice 5 (or sooner, they are not outside-specific): `json`'s types; a fetch, keep, show-age, retry recipe | three legs guessed `json`; currency and watcher Sonnet asked for the recipe |

Item 5 and the scope name in item 9 touch a record format and a security surface, so they belong in slice 1's and slice 3's "what must never happen" lists. Nothing here contradicts Ben's ruling of 2026-12-21.

## What could tilt it

- One leg per task and tier; only the watcher has two, so a difference between Haiku and Sonnet is one sample.
- Nothing ran. A leg's restart handling is what it believes, and mine is what I read.
- The legs could read `check.js`, and its "the task needs a `Wake`" rule pushed the currency leg.
- The alternatives were read after the Program was written (all four transcripts show that order), so both comparisons favor what the leg had already built.
- The draft is mine, written from the design; its A072, its friendly `get` and its imports from two packages are artifacts of paper.
- A user `CLAUDE.md` may have been loaded (guide-trial README, "What could tilt it").
