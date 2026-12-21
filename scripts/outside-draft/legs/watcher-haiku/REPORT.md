# Report: the vendor status watcher

Files: `program.bench`, `responses.json`, `test.wbrun`. `./check.sh` prints `all passed`. Sections 6 and 7 come after the two `ALT-` drafts, which I read only after writing sections 1 to 5.

## 1. How hard it was

**4 of 5.** The hard part was not the Bench syntax. It was the loop: one `Fetch` output and one `Wake` output, each shared by several purposes, with a button needed to start it. Routing the status poll and the chat message through one `gets` port and telling them apart by a string `tag` was the weakest spot, and a `Woke` timer had to be re-armed without ever leaving two timers running.

## 2. The state machine

Every step is one of four things: a check click, a timer that fired (`Woke`), an answer to a status poll or a chat message (`Fetched`), or nothing. The Program keeps what it watches (`seen`, the last state of each component), the history of changes, a `note` for the person, and one flag I added only to remember where it is in the loop: `armed`, true while a timer is set.

- **First step.** `init` cannot push a request, and a `.demand` clock steps only on an input. So the first poll needs a person's "Check now" click. Once a timer is set, the host keeps it and answers it in the next live run.
- **A restart.** `armed` is `persist`ed. Reopening the page finds it true, and the kept timer answers in that run. If the timer was lost instead, `armed` stays true, and a click cannot set a new one, so polling stops for good unless the host answers the lost wake with a refusal or a failure (which clears `armed`). I am unsure the draft guarantees that a kept wake is always answered; `[host.interrupted]` speaks of requests in a lost run, not of a timer that outlives one.
- **A second answer.** Two clicks in one step collapse (`check: [Check last 1]`), and `armed` stops a click from adding a timer while one is pending. A poll that runs alongside a timer's poll cannot double-report: the component's state is written in the same step as the message, so the second poll sees no change.
- **A timer that fires twice.** `armed` is cleared when a `Woke` arrives and set again only by the re-arm, so one chain is kept. Restarting with a stale `armed` is the case I cannot rule out (above).
- **A person who closes the page.** Nothing polls. The watch runs only while the page is open, and a timer that came due while closed answers at once on reopening. The history survives (`persist`), but the watch does not run unattended, and the messages would be held for approval anyway (section 3).
- **A failed message.** The host never retries, so a declined or failed message is not sent again; the change is still in the history, and the note says it was not sent.

## 3. Guesses and strains

Guesses (`GUESS:` in `program.bench`):

- `statusPage` has no auth. Settled by the default `auth = .none` in `packages/outside/outside.bench`, so the mark is redundant; I left it.
- The webhook takes a bearer token (`Authorization: Bearer`). The task says only "a token", so the header form is the team's to say. Settles it: the webhook's own docs.
- The limit numbers (`perRun` and `perMinute`). These are my numbers, not the team's. Nothing in the draft says what a sensible value is.
- A plain `f64` is accepted for `after: f64?` (`arm`). The checker accepts it, but `outside.bench` gives the field `none` as its default, and nothing says whether a plain value is wrapped.
- `print` returns the JSON text of a value. `data-files.md` lists `print(v)` without a return type.
- `Content-Type: application/json` on the webhook. The webhook spec would settle it.
- `field` takes a `Json` and answers `Json?`, and `asList` answers optional. `data-files.md` says only "all optional", not what each takes.

The checker accepted every one of these. Its acceptance says nothing about the types themselves.

Strains (`STRAIN:`):

- **One output port for two purposes.** I wanted a port for the status poll and another for the chat message. The draft allows one `Fetch` output per step, so both requests share `gets`, and the outcome is told apart only by its `tag`. Settled by: a port per purpose, or a `tag` that the outcome union carries as its type.
- **Routing by a string.** `request.tag == "status"` is a string compare. A typo sends a status answer to the chat branch, and no check can see it. Same cure as above.
- **The button that starts the watch.** The draft gives no way for a `.demand` Program to take its first step on its own, so a "Check now" button is the first step. I wanted the watch to start when the page opens.
- **Every message is a write.** A `POST` is held for a person's approval, one dialog per message. I wanted a message posted without a dialog. The only way round is a policy the person writes beforehand, and the draft does not say how to write one.

## 4. Where the draft misled me

- `[host.request]`: clear.
- `[host.outcome-port]`: clear as to the checker. In practice `wb run` refuses the Program on the A072 findings (`wb run program.bench` prints `program.bench did not check, so nothing ran`), though `check.sh` accepts them. The draft says `wb bench play`, `wb preview` and `wb bundle` may refuse; it does not name `wb run`, which the headless test needs. **misled**
- `[host.headless]`: the same gap. The draft promises `wb run` answers requests from a response file; in this build it does not run the Program at all. `test.wbrun` is written and checked for shape only. **misled**
- `[host.responses]`: clear. The rows cannot carry a tag, so two `fetch` rows to one origin differ only by `path` and `method`. The response file works, but routing depends on row order.
- `[host.secret]`: the draft's examples put `secret("<name>")` inline in an endpoint's `auth:`, and say it may go "nowhere else". Rule 3 makes it a top-level `let`, which the checker accepted. The draft and the rules say different things about where it sits. **misled**
- `[host.wake]`: `Wake(after: <seconds>)` is shown with a plain number, but `outside.bench` makes `after` optional. Whether a plain value is accepted is a guess (section 3). **unsure**
- `[host.approval]`: clear on what happens to a write. **missing** on the unattended case: the table says a job runner starts the Program and "a write is declined unless a policy the person wrote beforehand allows its destination", but no page says how to write that policy.
- `[host.interrupted]`: **unsure** whether a timer that outlives its run is answered at all, or is one of the lost requests.
- `[host.limit]`: **unsure** what "per run" means for a page left open for days. I could not tell whether the limit counts a page's run or each open.
- `[lang.clock]` (`.demand`): **missing** a statement of how a `.demand` Program takes its first step, and whether opening a page counts as an input.
- `[host.persist-size]`: clear. The 64-byte string count sets my history cap at 100 changes; the checker's A101 accepted it.
- `[host.destination]`, `[host.endpoint]`, `[host.fetch]`, `[host.blob-read]`: clear.
- `[host.outcome-needed]`: clear.

## 5. What I would change, most important first

1. **A port per purpose.** A `Fetch` output for each of several destinations, or an outcome union that carries its tag as its type. Routing by a string is the weakest point of this Program.
2. **Unattended writes.** Say how a person writes a standing approval for a destination and method (for example, `post` to `hooks.example.org/notify`). Without it a watcher cannot post a message with nobody at the screen.
3. **The first step.** Say whether opening a page is an input to a `.demand` Program, or let `init` (or a `clock`) start a request. Both would remove the button.
4. **The timer's type.** Make `after` plain and `at` optional, or state the optional rule. Then I can drop the GUESS.
5. **A072 on `wb run`.** Let the host lift it for `wb run` as the checker does, and say which verbs refuse a Program with two outcome unions.
6. **The meaning of `limit:`.** Say what a run is for a page left open for days.
7. **The `json` types.** A table of which functions take a `Json` and which a `Json?`, and what `print` returns.

## 6. A type for outside text (`draft/ALT-OUTSIDE-TEXT.md`)

**Lines that would change**, in `program.bench`:

- `let body = response.body.asText() ?? ""`: `asText` now answers `Outside`, and the `?? ""` fallback needs an `Outside` empty value that the draft does not give. This is a gap in the draft, not a choice I made.
- `textOf`: the one place vendor JSON becomes a `String`. One `trust` call, with the `why`: "the vendor's status words, kept and shown as plain text; they choose no request and no destination."
- `notify`: the body is a JSON string of vendor words. One `trust` call, with the `why`: "the webhook reads its `text` field as a message; the vendor's words are its content, not an address."
- `parse(body)` takes `Outside` as it is, and `field` and `asList` keep it `Outside`, so no other line changes.

That is **two `trust` calls** and one fallback the draft leaves open.

**Would it have caught anything?** Not a bug in this Program. What it would have done is list the two places where the vendor's words reach the team chat and the person's note, which is what a reviewer would want to read. The `observe` comparisons (`s.id == c.id`) are on text already trusted in `textOf`, so they need nothing more.

**Which I would rather write:** the `Outside` type, at these two calls. The vendor's text is the one input here that no one on the team wrote, and the chat is where it lands. The price is the interpolation ban, which makes every `st.note = "… {updated}"` line a trust call or a rewrite; I would accept that for a watcher like this, and not for a Program that shows only its own numbers.

## 7. Sequential syntax (`draft/ALT-SEQUENTIAL.md`, `sequential.txt`)

**Lines.** The explicit workflow in `program.bench`, from `poll` to the end of `step`, is 131 lines (106 of code, without blanks or comments). `sequential.txt` is 42 lines (30 of code). That is not like for like: the sequential version leaves out `observe` and `applyStatus`, which are about 45 lines of code in the explicit one, and I stood in one invented call, `changesOf`, for them. Add those back and the two are close in size.

**What the rewrite removed.** `armed` and the `Woke` case in `step`. The string `tag` compare (`request.tag == "status"`), since an `await` already knows which request it sent, so the outcome lands where it was asked for. The sharing of `gets` between the poll and the message (STRAIN 1 and 2 in `program.bench`); each `await` has its own port.

**What it hid, or made me guess** (each marked `INVENTED` in `sequential.txt`):

- What `while true` ends on. I chose that a refused or failed timer ends the task. The explicit version leaves the next click to re-arm, so the same thing happens, but only if a click comes.
- `start watch()` takes no arguments, and a second click while it runs is ignored. That replaces the `armed` guard, so the guard moves from a flag I can read to a rule of the draft.
- Whether a refusal inside a `for` loop ends the task. I chose not: a message that is declined does not stop the watch.
- The `.done(request) => { }` arm, which is empty, and whether an empty block is written at all.

**What it does not say, and this matters most.** A task waiting on a `Woke` has a place in the loop that is neither kept nor shown. The draft says a task "survives closing the page" is not designed. The explicit version keeps `armed` and answers the kept wake when the page reopens; a task that is waiting has no such field, so reopening the page would need a click. The draft also does not say what an edit to the code does to a waiting task.

**Which I would rather write:** the sequential version, for the watch itself. It reads the way the task was described: poll, report, wait, repeat. **Which I would rather review:** the explicit one. Its restart behavior is written down in `persist armed` and in `step`, where a reviewer can see it; the sequential task's waiting place is not written anywhere a reviewer can read until the draft says what it does.
