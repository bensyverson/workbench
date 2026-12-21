# Report: status watcher

## What you have, and what has not been shown

`program.bench` checks the status page every five minutes, keeps the last 80 state changes between visits, shows the current state and that history, and posts one chat message per check that finds changes. `./check.sh` says `all passed`.

**It has not run.** The calls-out parts are a paper draft, and `wb run` does not yet take `--responses`. `test.wbrun` and `responses.json` are untried. I did run the pure helpers (`components`, `stamp`) with `wb bench run` on both sample status files, a member-less component and non-JSON text, and they gave what I expected.

Before relying on a real version:
- **Chat token:** I assumed the webhook takes it as `Authorization: Bearer <chat-token>`. Check that with whoever runs the webhook.
- **Approval:** by the draft, every post is held until you approve it (you may allow the destination for the rest of the run). With nobody there, it is declined unless you wrote a policy allowing it. So it does not notify the team by itself out of the box.
- **It only watches while open** (a tab, or the artifact's page). Changes made while closed show as one difference at the next open; anything that changed and changed back is missed.
- **Where it can run:** the draft says a Claude artifact has no network, so this would need a plain page, and the status and chat servers would have to allow the browser's origin (CORS). The samples cannot tell whether they do.

## 1. How hard it was

2 of 5. The request and outcome shape is small and clear. The hardest part was the life cycle around it: getting a first step, and not ending up with two chains of five-minute checks after a restart, since a `Wake` outlives its run.

## 2. The state machine

**First step.** `init` cannot push a request and a `.demand` clock never steps by itself, so I used `.tick(seconds: 1)` only to get one step, guarded by `started`. It costs a step every second for the sake of one.

**State added only to remember where I was:** `started`; `checking` (a check is in flight, so Check now and a wake do not start a second); `chain` (persisted; part of each check's and wake's tag); `batches` and `Change.batch` (which changes one post carried); `Change.post` and `why` (the post's progress).

**What could go wrong, and what I did:**
- *Restart:* the old run's wake is still kept. Each run takes `chain + 1`, so the old wake and the old check's `interrupted` answer are ignored. An old post's `interrupted` answer is not ignored: it marks the changes "may have arrived", and only a click sends again.
- *Second answer:* the draft promises one. A second would find `checking` false and arm nothing.
- *Timer fires twice:* the same guard.
- *Person closes the page:* `known`, `history`, `chain` are persisted. A pending post comes back `interrupted`.
- *Refused timer:* the page says automatic checks stopped; Check now starts a new chain.
- *Approval dialog left open:* checks continue; the change reads "waiting to be sent".

**Unsure it works:** whether `persist` is restored before the first step *and* before a kept wake or interrupted answer is delivered (I read HOST.md `[host.persist]` as yes); whether `wb run` fires a wake with no response row; two open copies, which each post (the store is last write wins). `checked` is persisted so a reopened page shows how old its state is.

## 3. Guesses and strains

| Mark | What in the pages would have settled it |
|---|---|
| GUESS: import from `outside` | OUTSIDE.md says so loosely; one example `use` line |
| GUESS: `perRun` 0 means no limit | the package comment says it; `[host.limit]` should too, and say what a long-running Program should write |
| GUESS: bearer token | not the draft's to settle: the task did not say how the webhook takes it |
| GUESS: `Char` interpolates | a line on strings in start.md (it ran) |
| GUESS: `i64` arithmetic | the same (it ran) |
| GUESS: `field`, `asString`, `asList` types | data-files.md gives names and "all optional", not signatures (they ran) |
| STRAIN: `Json?` read as `.null` | accessors that take `Json?`, or one `stringAt(v, key)` |
| STRAIN: `request` bound per arm | a common `answered.request` on an outcome union |

Unmarked assumptions: `{why}` prints a `Refusal` readably; `Wake` needs no response row headless.

## 4. Where the draft misled me

Nothing contradicted the checker apart from A072, which the pages warn of. The cost is that nothing runs the Program: `wb run` rejects `--responses`, and `wb bench run`, even on one helper in a copy of the file, stops on A072. `[host.headless]` says every request without an answer is refused `.notOffered`, then says a wake fires when the run's time passes it; the response file has no `wake` row. The reader cannot tell which wins.

- [host.request]: clear
- [host.outcome-port]: clear
- [host.destination]: clear
- [host.endpoint]: clear
- [host.secret]: clear
- [host.limit]: unsure
- [host.fetch]: clear
- [host.wake]: unsure
- [host.approval]: clear
- [host.interrupted]: clear
- [host.headless]: unsure
- [host.responses]: clear
- [host.persist]: clear

## 5. What I would change

1. **A start:** a `Started` input, or let `init` return requests. A one-second tick to get one step is the worst line in the Program.
2. **Timers that do not multiply:** let a `Wake` with the same tag replace the pending one. That removes `chain`, the stale-wake checks and most of section 2.
3. **Say how `wake` behaves headless**, and allow `wake` rows so a refused timer can be tested. I could not test that path.
4. **Outcomes:** a way to reach `request` without repeating it in each arm.
5. **Standing approval:** let a destination declare a fixed, person-approved notification, or say plainly that an unattended notifier needs a policy and show what one looks like.
6. **Pages:** one whole worked example of fetch, wake and persist together.

## 6. A type for outside text

**Lines that change:** `member` (the one place vendor strings become `String`), `components` (`asText` gives `Outside`; the `?? ""` needs an `Outside` empty or a `match`), and nothing else if `member` trusts. The status `note`, shown only, could stay `Outside` if `persist` accepted it; the draft only says a `String` field needs `trust`.

**`trust` calls:** one, in `member`. Why: "vendor's component id, name, state and note: compared and stored, shown as text, and put in a chat message a person sees whole before it is sent."

**Would it have caught anything?** No bug. It does point at a real gap: vendor text goes into the chat message with only a 60-character cut, so a component named to look like a mention or a link would be posted as such. Approval shows it; `trust` alone would not remove it. A single helper also makes one `why` cover four uses, so the list a reviewer reads would be short and vague.

**Which I would write:** plain `String` for this Program. I would want `Outside` in a Program that puts outside text in a model prompt or a tool input.

## 7. Sequential syntax

**Size:** the workflow (`startCheck`, `delivered`, `post`, `observe`, `clock` and `step`) is about 150 lines in `program.bench`; `sequential.txt` has about 75 lines of task code, leaning on unwritten helpers (`record`, `mark`, `chatRequest`), so a fair figure is about 110.

**Removed:** `checking`, `chain`, the tags that route answers, the outcome loop and the `.post` test on each arm.

**Hid or made me guess:** what survives a restart, which is the hard part here. It also needed `loop`, `now()`, a task with an argument, waiting for a wake *or* a click (with cancelling), and a rule for edits. If tasks die with the run, a kept wake and the `interrupted` answer must be dropped by the host, and the "may have arrived" mark is lost unless written by hand.

**Write / review:** I would rather write the sequential one. I would rather review the state machine until restart behavior is designed, because there the persisted fields show what survives.
