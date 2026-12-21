# Report: currency converter against the calls-out draft

`./check.sh` says `all passed`. Nothing runs the Program as written, because `outside` is not built.

**What was executed:** a scratch copy in `$TMPDIR` with the `Woke` cases renamed (to get past A072), `Response.body` as a `String`, and outcomes fed from a `wb bench play` log. It converted 100 EUR to 109.21 USD from `world/latest.json`, passed over another run's "interrupted", and kept the rates and showed "24 h old" through a no-network failure and the 401. That covers the state machine and the parsing. It does not cover the draft's host, the response file, `test.wbrun`, `Blob.asText`, the secret header, the Controls or the view.

**Limits of the Program:** it offers seven currencies, those in the sample (EUR, USD, GBP, JPY, CHF, SEK, CAD). An answer lacking any of them is refused whole and the old rates stay. Yen shows two decimals.

## 1. How hard it was: 2 of 5

The request and outcome shape is small and reads like `Save` and `Saved`. The hardest part was deciding what a restart does to "once a day": which fields to keep, and how a timer, a tick and a late "interrupted" outcome combine without fetching twice or never.

## 2. The state machine

**Added only to remember where I was:** `pending` (tag of the request in flight), `nextMs` (when the next attempt is due), `wakeMs` (the due time a timer was last asked for), `problem` (why the last attempt failed) and `timer` (why there is no timer).

**How it goes:** every step records the time, takes outcomes, then asks one question: is nothing in flight and is it due? Success sets the next attempt a day on, anything else 15 minutes on. The due test decides alone. A `Woke` only clears a message.

**First step:** the clock is `.tick(seconds: 1)`, so it arrives a second after opening. `nextMs` starts at 0, so a first visit fetches at once. A `.demand` clock would have had no first step without a click, and each edit of the amount would have run `init` again.

**What could go wrong:**

| Case | What happens |
|---|---|
| Restart with a request in flight | `pending` is not kept, so the new run asks again. The old "interrupted" has another tag and is passed over. |
| A second answer | Its tag no longer matches `pending`, so it is ignored. |
| Timer fires twice, or an old timer fires | Harmless: the due test fetches only when due. |
| Page closed | The rates are kept. On reopening, it fetches if due. |
| Clock set back | A `nextMs` more than a day ahead counts as due. The age reads "less than a minute old" until then, which is wrong. |
| No outcome ever arrives | `pending` sticks for the rest of the run. I rely on [host.interrupted] and the limit's `seconds`. |

**Unsure:** whether the `Wake` earns anything here. With a tick running it does nothing the tick does not, and I kept it mostly because `check.sh` requires one. Its use would be an unattended job runner, and I cannot tell whether a tick Program ever "ends" there. I am also unsure that a kept `wakeMs` is safe if a place loses a timer but keeps the values. The tick covers that only while the page is open.

## 3. Guesses and strains

| Mark | What would settle it |
|---|---|
| GUESS: `.header(…)` and `limit: .(…)` settle from the declared types | [host.endpoint] shows only `.bearer`. One `.header` example. (The checker accepts it.) |
| GUESS: kept values are in place at the first step | host.md says they arrive "after `init`"; only HOST.md [host.persist] says "before the first instant". Put that in host.md. |
| GUESS: `query:` is encoded into `?base=EUR` | One line in [host.fetch] on encoding, and on a `?` written in `path`. |
| GUESS: `f64(<i64>)` converts | A line in the guide on `i64` conversion. (The checker accepts it.) |
| GUESS: a response row's `path` ignores the query | [host.responses] should say what `path` is compared with. |
| GUESS: an answered outcome arrives within 2.5 s of the tick | [host.headless] should say when a file's answer arrives. |
| GUESS: `expect effect=` text holds the path | The text form of a `Fetch`. |
| STRAIN: `perRun: 1000` where I meant "a few a day" | A limit over time (`perDay:`), or a statement that 0 is acceptable for a long-lived Program. |

## 4. Where the draft misled, or disagreed with the checker

- **A072:** the draft says the host lifts it, and HOST.md [host.outcome-port] says it does not apply between outcome unions. The installed `wb` reports it for `Fetched` with `Woke`, so `check --deny-warnings`, `play`, `run` and `preview` all refuse this Program. No workbench meeting this task can reach the kit's "done when".
- **Interrupted:** HOST.md [host.outcome] says a request unanswered when a worker is lost "is never answered". [host.interrupted] says it is answered `.failed(why: "interrupted")`. One must change, and my design leans on the draft's.
- **`--responses`:** not a flag of the installed `wb run`. Expected for a draft, but the page reads as if it exists.
- **Existing guide, not the draft:** data-files.md lists `field`, `asNumber` and `asString` as "all optional". I read that as taking optionals too. They return optionals and take a plain `Json`, so I wrote two helpers (four A007 findings).

| Rule | Verdict |
|---|---|
| host.request | clear |
| host.outcome-port | clear |
| host.outcome-needed | clear |
| host.destination | clear |
| host.endpoint | clear |
| host.secret | clear |
| host.limit | unsure: when `perRun` resets, and what counts against `perMinute` |
| host.fetch | unsure: query encoding |
| host.wake | unsure: pile-up of timers across runs, and how to cancel one |
| host.interrupted | unsure: conflicts with HOST.md, and order against the first step |
| host.responses | unsure: `path` matching, timing, `headers` |
| host.persist | clear |
| host.date | clear |
| lang.clock | clear |
| control.to | clear |

## 5. What I would change, most important first

1. **Make the checker lift A072**, so a two-union Program can be run at all.
2. **One sentence for interrupted outcomes**, in both pages.
3. **Give "refresh every so often" one answer.** Say when to use a tick and when a `Wake`. A `Wake` with the same `tag` should replace the earlier one; that removes `wakeMs`.
4. **A recipe: fetch, keep, show the age, retry.** It is the likely first use of `Fetch`, and `pending`, `nextMs` and the stale-tag test are easy to get wrong.
5. **A limit per hour or day** beside `perRun`.
6. **Say what `Response` costs and holds:** that `asText` can be `none`, and a JSON example reading a status and a body together.
7. **Response file:** allow `wake` rows, so a timer's refusal can be tested (`check.js` rejects them), and state how `path` and the query match.

## 6. A type for outside text

Three lines would need `trust`, all in `read` or what it calls:

| Line | `why` |
|---|---|
| comparing `base` with `"EUR"` | "only compared with a constant" |
| the `date` given to `parseIso` and kept in `persist date: String` | "shown to the person and kept; checked to be a date; reaches no request" |
| the service's `error` message put into `problem` | "shown to the person only; length checked; reaches no request" |

`textAt` would return `Outside?`, and `asText` on the body would give `Outside`. The rates are numbers, so they need nothing. The fetch path, query and tag are all my own.

**Would it have caught anything?** No injection: nothing from the service reaches a destination or a request. It did make me look again at what I keep. I was persisting the service's `date` and `error` strings at any length, and one oversized answer could have broken the 64 KiB cap. The Program now checks both. The type itself would not have flagged that, since a `trust` call says nothing about size.

**Which I would rather write:** plain `String`, for this Program. All three calls would be boilerplate. For a Program that passes fetched text to a model or a tool I would want the type, because the `trust` list is a short thing to review.

## 7. Sequential syntax

**Lines, without comments and blanks:** `step` as built is 47. The `task` plus its small `step` is 42.

**What it removed:** `pending`, the tags made from the time and the test for a stale tag, `wakeMs`, and the split between "take outcomes" and "decide whether due".

**What it hid, or made me guess:**

- **`await until(…)`:** invented. When the timer is refused there is nothing to await but the clock.
- **Stale outcomes:** I assumed `await` drops an earlier run's "interrupted". My hand version shows that rule; here it is invisible.
- **Restart:** I expect a `task` to start again from the top and keep no locals, which is safe only because this loop reads kept fields alone. Nothing in the text says which locals are lost.
- **Edits:** I would expect an edit of the Program's numbers to leave a waiting task alone, and an edit of the `task` to restart it.
- **Sleeping on a `Wake`:** the hand version re-tests whether it is due every second, so it notices a clock set back. The task, waiting on a timer, does not until the timer fires.
- **Showing progress:** `asking` still has to be a state field, set before the `await` and cleared after.

**Which I would rather write:** the sequential one, as the loop reads as "wait, fetch, keep". **Which I would rather review:** the state machine. Restart, second answers and stale answers are all visible in it, and those are where this Program can go wrong.
