# Calling out: the draft of the new parts of `host`

**A draft, for paper.** It adds to the `host` package (reference/HOST.md) the ways a Bench Program calls outside itself: fetch over the network, ask a model, invoke a tool, wake on a timer. Nothing here is built. The names are in `packages/outside/outside.bench`; in the kit they will be `host`'s, so read `use outside { … }` as that. `check.sh` checks a Program against it; nothing runs it.

Syntax shown as `<name>` is a placeholder: take names and numbers from your task, never from a snippet.

## The idea

**[host.request]** A call out is a request record a step pushes on an event output, answered by an outcome on an event input, exactly as `Save` is answered by `Saved` (HOST.md `[host.effect]`). No step waits. The host performs a request after the step's instant commits; its outcome arrives on a later instant, carries its request, and is logged. A replay reads the log and calls nobody.

| Request | Outcome | `.done` carries | Capability |
|---|---|---|---|
| `Fetch` | `Fetched` | the request and `response: Response` | `host.net <origin>` |
| `Ask` | `Answered` | the request and `answer: Answer` | `host.model <tier>` |
| `Invoke` | `Invoked` | the request and `result: String` (JSON text) | `host.tool <server>/<name>` |
| `Wake` | `Woke` | the request | `host.wake` |

```
fn step(st: inout <State>, p: <B>, <gets>: inout [Fetch max <n>], <got>: [Fetched max <m>]) {
  for <a> in <got> {
    match <a> {
      .done(request, response) => { … }
      .refused(request, why) => { … }
      .failed(request, why) => { … }
    }
  }
}
```

- **[host.outcome-port]** A step has at most one event output of each request type and one event input of its outcome union. Several destinations share one port: read `request.to`, or give each request a `tag` that says what it is for. Two equal requests have outcomes you cannot tell apart.
- **[host.outcome-needed]** A Program that pushes a request takes its outcome union as an input.
- A clock is what it always was (MODULES.md `[lang.clock]`): a `.demand` Program steps only when an input arrives.
- `wb bench check` alone reports A072 when two outcome unions share a case name. The host lifts that; `check.sh` accepts it.

## Destinations are constants

**[host.destination]** Where a request may go is a value made only in a top-level `let`: never in `step`, a view or anything they call. So the set of places a Program can reach is read from its text, a person consents to that list, and no text that arrives at run time can add to it.

```
let <api>: Endpoint = Endpoint(origin: "https://<origin>", auth: .bearer(key: secret("<name>")), limit: .(perRun: <n>, perMinute: <n>))
let <brain>: Model = Model(tier: .<tier>, search: <bool>, limit: .(perRun: <n>, tokens: <n>))
let <action>: Tool = Tool(server: "<connector>", name: "<tool>", effect: .<reads or writes>, limit: .(perRun: <n>))
```

- **[host.endpoint]** `origin` is a scheme and a host, with no path. The path, query, headers and body are the request's, and may be computed at run time.
- **[host.model]** `tier` is a size of model, not a name. `search: true` lets the model search the web, and is listed apart for the person.
- **[host.tool]** A tool is one of the person's connectors. `effect` says whether it changes anything outside.

**[host.secret]** A secret is a name, never a value. `secret("<name>")` can go in an endpoint's `auth:` and nowhere else; the host looks the name up when it performs the request and attaches it to that origin alone. No Bench expression reads its value, it is in no record, and there is no other way to carry a key: never write one as text.

**[host.limit]** A destination says what it may cost. A request past a limit is `.refused(why: .limited)`, never a trap. The place may lower a limit, never raise it. The host never retries by itself.

## Fetch

**[host.fetch]** `Fetch(to: <api>, method: .<method>, path: "<path>", query: [.(name: "<name>", value: "<value>")], headers: [.(name: "<name>", value: "<value>")], body: <text>, tag: "<purpose>")`. `get(<api>, "<path>", "<purpose>")` is a GET.

- **A status is data.** An answer of any status is `.done`; read `response.status`. `.failed` is the attempt going wrong: no route, a timeout, an interruption.
- `response.body` is a `Blob`: read it with `asText`, imported from `host` (HOST.md `[host.blob-read]`). `response.headers` holds a short fixed list and the names the request's `want` asks for.
- The page sends no cookies, and a redirect to another origin is not followed.
- A response larger than the limit's `bytes` is `.refused(why: .tooLarge)`.

## Ask a model

**[host.ask]** `Ask(to: <brain>, system: "<instructions>", messages: [.(from: .user, text: <text>)], format: .<format>, tag: "<purpose>")`, or `ask(<brain>, <prompt>, "<purpose>")` for one user message.

- The answer is text in `answer.text` (with `.json`, the text of a JSON value; parse it with the `json` package). `answer.truncated` says it was cut short. `tokensIn` and `tokensOut` are `none` where the place does not report them.
- **A model never calls a tool.** Its answer is data: the Program parses it and decides what to do.

## Invoke a tool

**[host.invoke]** `Invoke(to: <action>, input: <JSON text>, tag: "<purpose>")`; `.done(request, result)` carries the result as JSON text.

## Wake

**[host.wake]** `Wake(after: <seconds>, tag: "<purpose>")`, or `Wake(at: <WallTime>, tag: "<purpose>")`, answered by `Woke.done(request)` at that time: a timer on any clock.

- **A wake outlives its run.** The place keeps it beside the Program's kept values and answers it in whichever run is live when it comes due: at once, if the time passed while nothing ran.

## What the person approves

**[host.approval]** A request that changes the world is **held by the host until the person approves that exact request**: a `Fetch` whose method is not `.get` or `.head`, and an `Invoke` of a tool whose `effect` is `.writes`. The host shows the destination and the whole payload in its own dialog. A yes performs it; a no is `.refused(why: .declined)`. The person may allow a destination for the rest of the run. A read asks nothing once its destination is granted.

- The Program writes nothing for this. Anything softer (choose, edit, then send) is the Program's own view and Controls.
- Unattended, a write is declined unless a policy the person wrote beforehand allows its destination.

**[host.interrupted]** Every request gets exactly one outcome. One still unanswered when a run is lost is answered `.failed(why: "interrupted")` in the next: the request may or may not have landed.

## Text from outside

Anything a fetch, a tool or a model returns may be written to steer the Program. It cannot add a destination ([host.destination]), a model's answer cannot call anything ([host.ask]), and a write is shown to the person whole ([host.approval]).

## Testing with no network

**[host.headless]** In `wb run`, every request is refused `.notOffered` unless an answer is given, so a run is a pure function of its arguments. A wake fires when the run's time passes it (`wait for=<seconds>`).

**[host.responses]** `wb run <program>.bench --responses <file>` answers requests from a JSON array of rows. A request takes the first unused row that matches it; a request no row matches is refused and listed.

```
[
  {"request": "fetch",  "to": "<origin>", "path": "<path>", "outcome": "done", "status": <n>, "headers": {"<name>": "<value>"}, "body": "<file>"},
  {"request": "ask",    "tier": "<tier>", "contains": "<words of the prompt>", "outcome": "done", "text": "<answer>"},
  {"request": "invoke", "server": "<connector>", "tool": "<tool>", "outcome": "done", "result": "<file>"},
  {"request": "<kind>", …, "outcome": "refused", "why": "<notOffered, declined, tooLarge or limited>"},
  {"request": "<kind>", …, "outcome": "failed", "why": "<text>"}
]
```

- A row that leaves out a matching field matches any value of it. A write a row answers `done` counts as approved.
- A record of an earlier run is also a response file: each request gets the outcome that record holds for an equal request.
- In a script, `respond to=<port> outcome=<done, refused or failed> …` sets the answer to the next request on `<port>`, with the fields of a row (`status=`, `body=<file>`, `text="<answer>"`, `result=<file>`, `why=`). `expect effect=<port> has="<text>"` reads what was asked, `expect store=<field> has="<text>"` what was kept. `--store <file>` keeps `persist` fields between runs.

## Where it works

| | A Claude artifact | A plain page | `wb run` |
|---|---|---|---|
| Fetch | refused up front (no network) | where the other origin allows the browser | simulated |
| Ask | the viewer's account | with a key the person types | simulated |
| Tool | the viewer's connectors | not offered | simulated |
| Wake | while the page is open | while the tab is open | the run's time |
| Unattended | no | no | a job runner starts the Program, it does what is due, and ends |
