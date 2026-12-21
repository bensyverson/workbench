# Report: support triage against the outside-calls draft

`./check.sh` says `all passed`. Nothing has run the Program, so `responses.json` and `test.wbrun` are untested.

## 1. How hard it was

**3 of 5.** The request and outcome shapes, destinations and secrets were easy. The hardest part was not losing or repeating a send across a reload: deciding what to `persist`, and when, so that a dealt message never comes back and an unsent one is not hidden. Next hardest was input ordering, because the fix the pages recommend (one union port) cannot take a Control.

## 2. The state machine

Each card goes `waiting → asking → ready → sending → gone`, or `→ unsure` when a send has no clear answer. A refused send goes back to `ready`. A failed or refused ask also goes to `ready`, with an empty draft that you can write yourself.

**State added only to remember where I was:** `started` (has the first fetch gone), `fetching`, each card's `status`, `open`, and the persisted `pending` list (approved, not yet confirmed).

**What could go wrong:**
- **Restart or closed page.** Drafts and your edits are not kept, so they are asked for again, which costs model calls. `dealt` and `pending` are kept. An approved message with no confirmed send shows as "send unconfirmed", with "It was sent" and "Review again".
- **Second answer.** An ask outcome applies only to a card still `asking`, and Approve only to a card that is `ready`.
- **A timer that fires twice.** There is no `Wake`. The 1/10 s tick is guarded by `started`, `fetching` and `status`.
- **A full memory.** `dealt` holds 700 ids. Past that the oldest is forgotten, and that message could show again if the feed still lists it. The screen says so when it happens. This breaks "never again" in the long run, and `persist` gives no way around it (64 KiB, 64 bytes counted per `String`).

**First step:** a `.tick` clock. `init` cannot push a request, and `.demand` steps only on input. A `Wake` cannot help, because pushing one already needs a step.

**What I am unsure works:**
- `persist` writes are coalesced (`[host.persist]`). The pages do not say that `pending` is written before the send is performed. A page closed in that gap could show an already-sent message as new.
- The order of an interrupted outcome and the new run's fetch. I handle both orders.
- Whether `play` on a textarea, echoing state ten times a second, disturbs typing.
- Approve and the host's own approval dialog give two confirmations per send.

## 3. Guesses and strains

| Where | What | What would have settled it |
|---|---|---|
| `takeFeed` | GUESS: feed shape `{"messages": […]}`; it lists old messages too | The task's sample shows the shape; nothing says whether the feed drops old messages or pages |
| `.failed` asks and fetches | GUESS: a new run gets old requests back as `.failed(why: "interrupted")`, request whole | `[host.interrupted]` could say which port and step they arrive on, and in what order with `persist` |
| send `.done` | GUESS: `"status": "sent"` means sent | The connector's result schema |
| `test.wbrun` | GUESS: `text=` takes the `let` name; `control` plays a `.text` Control of an event input | A scripted example of a single-file Program with a `.text` input |
| `forgetPending` | STRAIN: a loop to remove one id | `remove` on a list, or `filter` keeping `max` |
| `clock` | STRAIN: a tick only to get a first step | A start event, or `.demand` stepping once after the store is read |
| `step` ports | STRAIN: three ports where one ordered union is wanted | Controls on union-port cases |
| `sends.push` | STRAIN: approving twice | A way for a Program's approval view, showing the exact payload, to be the host's approval |

## 4. Where the draft and pages misled me

- `views-and-controls.md` shows `export builder` in a single checked Program; in my file `export` was refused (A054).
- `traps.md` says to use one union port when order matters. Only `VIEWS.md` says such a port cannot be a Control name, and A085 then listed only my outputs, not what was wrong.
- `OUTSIDE.md` does not say whether `[host.limit]`'s `perMinute` refuses or delays. I read it as `.refused(.limited)`.

Rule ids relied on:

    host.request: clear
    host.outcome-port: clear
    host.outcome-needed: clear
    host.destination: clear
    host.endpoint: clear
    host.model: clear
    host.tool: clear
    host.secret: clear
    host.limit: unsure
    host.fetch: clear
    host.ask: clear
    host.invoke: unsure
    host.approval: clear
    host.interrupted: unsure
    host.headless: clear
    host.responses: unsure
    host.persist: unsure
    host.persist-size: clear
    lang.clock: clear
    port.no-shared-order: clear
    port.union: misled
    control.record: clear
    A072: clear
    A054: misled
    A085: misled

`host.invoke` is unsure because it does not say how a tool's own error arrives: as `.failed`, or as `.done` with an error in the JSON.

## 5. What I would change

1. **Sends and reloads.** Give the Program a way to know `persist` is written before a write request is performed, or have the host keep unanswered writes and their outcomes for it.
2. **A first step.** Add a start input, or step once after the store is read.
3. **Controls on union ports**, or an order shared across event inputs.
4. **One approval.** Let a declared view be the approval for a writing tool.
5. **Response rows** should match on `tag`, and invoke rows on words of `input`. My two invoke rows work only by their order.
6. **Script verbs** need a "reload the run" step, so interrupted outcomes can be tested.
7. **Pages:** one full single-file example with fetch, ask, invoke and persist, and a note on a tool's error results.

## 6. A type for outside text

**What would change.** `asText` and `parse` pass `Outside` through, so the reading code stays the same. About 8 `trust` calls would be needed, mostly in `takeFeed`, `takeAnswer` and the send's `.done`:

| Value | `why` it would say |
|---|---|
| message id | "only compared, kept and used as a tag" |
| sender | "the reply goes to whoever wrote; shown on the card before Approve" |
| subject, body (prompt) | "the model has no tools; its answer is shown before anything is sent" (2 calls) |
| sort | "matched against three known words" |
| draft subject, reply | "editable, and sent only after the person approves" (2 calls) |
| send status | "compared with the word sent" |

The note that quotes an unconfirmed send's `result` would also need one, or the outside-text view node.

**Would it have caught anything?** No bug. The newsletter's instructions cannot pick a recipient, because `to` comes from the feed's sender and a write is shown whole. It would make a reviewer look at that line, where a forged sender decides who gets the reply.

**Which I would rather write:** plain `String`. Here nearly all the outside text must be trusted to do the task, so the `trust` list would repeat the data flow. I would want it for a Program that builds paths or tool names from outside text.

## 7. Sequential syntax

**Lines.** The hand-written `step` is 203 lines. `sequential.txt` is 99, but it leaves out the typing and small-verb code, which stays as it is (about 40 lines). That makes about 140 against 203.

**What it removed:** routing outcomes back to cards by `tag`, the `asking` bookkeeping for drafts, the `fetching` flag, and the three outcome loops.

**What it hid or made me guess:**
- **Concurrency.** Drafts now come one at a time, and a single `review` task blocks every other Approve and Skip while a send waits in the host's dialog. Clicks made meanwhile have no stated fate. Fixing this needs one task per card, and only one task of each name may run.
- **Reload.** An interrupted send belongs to a task that no longer exists. That is the case this Program most needs to handle.
- **Sharing an input** between `step` and `await act` had to be invented.
- **Check inbox** needs another `start` and a rule for a task that is already running.
- Card indexes must still be found again after each `await`, which is easy to forget when the code reads top to bottom.

**Which I would rather write and review:** the state machine, for both. The sequential version is easier to read for the single happy path, but what matters here (double sends, reloads, clicks while waiting) is visible in the state machine and hidden in the tasks.
