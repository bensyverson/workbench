# Limits and approval: slice 3 of stage 8a, settled (2026-12-22)

Leaf `ShfozL`. It applies [the stage 8 design](2026-12-18-network-and-agent-workflows-design.md) (section 4, "Approval"; section 5, "Budgets and limits") and [the paper dogfood's changes](2026-12-21-stage-8a-paper-dogfood-findings.md) (items 3, 4 and 5) to the code as it stands at `80e7adcb`. Decided by the main thread, session 115; the last section says when Ben would pick otherwise. Readers it must serve: the triage assistant (asks, and later a mail tool), the watcher (one standing POST, nobody there), a currency converter (reads alone), and slice 4's tools.

**What is reachable today.** No place performs a `Fetch` yet (slice 6) and there are no tools (slice 4), so in a page nothing can be held until one of them lands. Asks are live, so limits matter at once. The approval half is built and tested through the page performer's test seam (`SessionRun`'s `performer` flag), and slice 4 is its first real user.

## Limits

```
/// The most requests a destination takes. Counted by the minute over the last hour and the last day.
export record Limit { perHour: int? = none, perDay: int? = none }

export record Endpoint { origin: String, auth: Auth = .none, limit: Limit = Limit() }
export record Model { tier: Tier = .balanced, search: bool = false, limit: Limit = Limit() }
```

1. **`Refusal` gains `limited`**, last in the enum: "past a limit the Program or the place sets". A request past its limit is refused at once, never queued, and never a trap. `sample`'s `rate_limited` becomes `.refused(why: .limited)` too.
2. **A limit below 1 stops the Program** as a bad `Endpoint` does (N022, and `wb check`).
3. **Both windows roll**, counted in whole minutes, so memory is bounded whatever the limit. The clock is the run's wall clock (headless: the simulated one, moved by `now`). A clock set back moves later counts to now: it frees nothing, and blocks nothing for longer than the window.
4. **Counted per file and destination, the limit itself left out of the key**, so changing a limit does not empty the count. Two constants that differ only in `limit` share one count, each held to its own.
5. **What counts:** a request that would otherwise be performed, or put to the person. One refused before that (a bad request, `.notOffered`, one held back as already sent) does not.

   > Changed after review, 2026-12-22: a write counts only once the store has confirmed the kept values, so one whose store fails, or that a new run leaves waiting for the store, spends nothing. One put to the person and declined stays counted. Counting before the store let a limit be spent on writes that never left.
6. **What does not reset it:** an edit, a restart, a lost worker, a person's new run. It is kept outside the run's worker, as the tally of writes is. **Closing the page forgets it**, and HOST.md says so.
7. **The run's list.** A destination an edit names is covered when the list holds one equal but for its limit, and that one's limit is no tighter. So lowering a limit asks nothing, and raising or removing one is held on the card, which names the limits (`host.model fast, at most 20 an hour`). `wb check` prints the same words, `--json` carries `limit`.
8. A record made before this slice has destinations with no `limit`; it still replays and still serves as a response file (a field with a default may be left out).

## Approval

9. **A write is held until the person says yes to that exact request.** A write is `wb_host::writes`: a fetch that is not `.get` or `.head`, and any kind not known to read. A read never asks.
10. **Where it sits.** The order in the run: already performed by a lost worker, denied, malformed or not on the list, not offered, limited, the store has the kept values, **the person**, handed over. A write whose store failed is never shown.

    > Changed after review, 2026-12-22: the order is already performed by a lost worker, denied, held back, malformed or not on the list, not offered, the store has the kept values, **limited**, the person, handed over. The limit is checked and counted immediately before the request goes on (`SessionRun::pass_on`), and the approval's hold goes after it.
11. **The dialog is the host's.** It is drawn by the core in a node of the page's own, over everything, whatever panes are open, never through a Program's view. It shows one write at a time, oldest first, with how many wait. It names the destination, the method, the path, the query, every header the Program set, the name of the secret sent (never a value), and the **whole** body: as text when it is UTF-8, else its size and hash. Text that would read differently from what is sent (control, bidirectional and invisible characters) is shown escaped. It says which part or Program asks.
12. **The buttons:** *Send*, *Don't send* (Escape too; nothing is the default for Enter), *Send all to `<destination>` until the run ends*, *Send none until the run ends*. They take no press for the first half second a write is shown, so a click meant for the page beneath does not land on them.
13. **"Until the run ends"** holds for one destination (the endpoint without its limit). Any new text, new run, state that starts over or recovery ends it.
14. **Only a person's press in the page answers it.** No verb of the page's agent, no book link, no Program gesture and no message from a view does.
15. A no is `.refused(why: .declined)`. Nothing new enters the record: it replays from the outcome.
16. **A held write whose moment is gone** (a branch from before it, a new run) leaves the dialog unperformed. While the run is scrubbed back the dialog stays, and its answer waits as any answer does.
17. **An equal write already sent** (`[host.outcome]`, "a run an edit starts does not repeat"): where a person can be asked, the dialog shows it with "An equal request was already sent" and lets them choose, instead of answering `interrupted` for them. *Send all* does not cover it. Headless it stays `interrupted`.
18. **After a lost worker**, a write the editor core remembers as handed over is `.failed(why: "interrupted")`, as now. One it does not remember never left (it is remembered before it is performed), so it is `.refused(why: .declined)`. Reads are as now.

## Headless, and the policy file

19. `respond` and `--responses` stand for the network **and** the person: `respond outcome=refused why=declined` plays a no. That is unchanged.
20. **`wb run --policy <file>`** plays a place with nobody to ask. A write it does not allow is `.refused(why: .declined)`, even where a row would answer it, and a `note:` lists it; the exit code is not changed by it. One it allows goes on to `respond` and the rows.

```
{"allow": [
  {"request": "fetch", "to": "<origin>", "method": "<method>", "path": "<path>"}
]}
```

- `request` and `to` are needed; `method` and `path` narrow the row, and match whole. The query, the headers and the body are not matched, and HOST.md says so.
- An unknown key, an `Endpoint` that is none, or a file that does not read exits 4 before anything runs, as a response file does.
- The watcher's case: one row for its standing POST; a POST to another path of the same origin is declined.
- **For slices 6 and 7:** live with no `--policy`, a write is declined. Grants of reads, and limits a person sets below the Program's, wait for `wb job`.

## What must never happen

- A write is performed that no person approved and no policy row allows.
- What the person read differs from what was sent, or part of it was not shown or not said to be cut.
- Anything but a person's press answers the dialog.
- A yes for one request covers another, except by *Send all*, and that outlives its run or reaches another destination.
- A write told `.declined` that did leave, or `interrupted` that did not.
- A request gets two outcomes, or none.
- A limit is passed by an edit, a restart, a lost worker, several pushes in one step, or a moved clock; or a limit never lets go.
- A read asks.

## Two halves, in parallel

| Half | Owns |
|---|---|
| **Limits** (1 to 8) | the `host` package's types, `Refusal`, `wb-host`'s destinations and scopes, a new count beside `session_run/writes.rs`, every match on `Refusal` in the kit and its examples |
| **Approval** (9 to 20) | a new `session_run/approval.rs` and its drawing in `chrome/`, `answer_interrupted` and `recall`, the policy file, `wb run --policy` |

Both touch `perform` and `fetch` in `session_run/effects.rs`, each with one call into a file of its own.

## Passed over, and when to pick it

| Decision | Instead, if |
|---|---|
| No `perMinute` (the design's draft had it) | a service with a per-minute rule shows it is needed; it would answer 429, which the Program sees |
| No token limit | a place that reports tokens performs asks (an artifact does not) |
| The count is forgotten when the page closes | the promise "at most n a day" must hold over reloads; then it goes in the browser's storage with the page's settings |
| A dialog over the page, not a card in the Timeline pane | it proves too loud; a pane can be hidden, and a Program would then wait with nothing on screen |
| A held write lost with its worker is declined, not shown again | the wait proves long in practice and people resent answering for nothing |
| The policy file has no limits and no grants of reads | `wb job` (slice 7) needs them |
| No `reload` verb in `wb run` (paper finding 7) | slice 5's legs cannot test a reload without it; headless answers every request at once, so none is ever pending there |
