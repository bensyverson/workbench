# Network, models, tools and agent workflows: a design for stage 8 (2026-12-18)

*A design pass for Ben's ruling, by a Fable agent at high effort, on what [the backlog](backlog.md) calls "chapter 2 stage 8, network and others" (`fetch` where the host allows it, `room`, a shared `db`, `sample`, `mcp`). The ask (Ben, 2026-12-18): "I could really see using a DSL to design a personal assistant or AI automation workflow." Nothing here is built. Every claim about the kit today cites the file it was read in; what was not checked is listed in section 10. Syntax shown as `<name>` is a placeholder: take names from your task, never from a snippet.*

**The design in one paragraph.** A network call, a model call and a tool call are each **a request the Program pushes on an event output, answered by an outcome that arrives as a logged input**: the effect kind stage 2 already built for `Save`, `Decode` and `Encode`. A replay reads the outcome from the record and calls nobody. Where a request may go (an origin, a tool, a model) is a **build-time constant**, so the capability set the kit already derives from use gains scopes with nothing declared, a person consents to a closed list, and text that comes back from the world cannot add a destination. A secret is a name, never a value. A request that changes the world is **held by the host until the person approves that exact request**. An unattended workflow is **a sequence of short recorded runs chained by `persist`**, not one endless run. I recommend splitting stage 8 in two, un-parking the half Ben asked about (calls out: 8a) now, and leaving the other half (other people: `room` and a shared `db`, 8b) parked.

**Why a workbench is a good home for this.** Three things the kit already has become the product for an agent workflow: the record is an audit log of everything the assistant asked and was told; the timeline lets a person scrub an agent run and edit the code against recorded answers without spending a token; and the simulators make an agent testable with no model and no network, which is also how a blind leg will build one.

## 1. Where this starts

Read, not assumed:

1. **The effect kind is built, and it is the precedent.** A request is a record pushed on an event output; the host performs it after the instant commits, never on a replay, never undone by a rewind; exactly one outcome arrives as a logged input on a later instant, and the outcome carries its request ([HOST.md](../bench/HOST.md) `[host.effect]`, `[host.effect-when]`, `[host.outcome]`). A request type is one row of `bench_check::EFFECTS` (three rows today: `crates/bench-check/src/effect.rs`) and one arm where the host performs it (`crates/wb-core/src/session_run/effects.rs`, `perform`). HOST.md says so itself: "A second request type is a row here, not a second path: the effect kind is built once."
2. **The results table was never built.** The converge's row 9 (a table of call results keyed by function, provider version and arguments) was the plan for text calls. Ben ruled text kit-owned on 2026-12-14, and the stage 5 plan's section 4 says "No `host.text` calls and no results table" ([the plan](2026-12-12-stage-5-text-calls-plan.md)). HOST.md names the call kind and says "Stage 2 has none". So the built precedent for recording an outside answer is the outcome of an effect, not the table. Section 3 weighs both.
3. **The capability set is derived from use and has five members.** `host.file.pick`, `host.date`, `host.store`, `host.file.save`, `host.image` (HOST.md `[host.by-use]`; `wb run --help` lists the same five under `--deny`, run on the main checkout's debug `wb` built 2026-12-18). `wb check` prints the set; `wb bundle` computes the artifact declaration from it (`wb_bundle::capabilities`, [wb-host README](../crates/wb-host/README.md)).
4. **Every capability ships with a simulator** (converge, agreed point 3; HOST.md `[host.headless]`): headless, a run is a pure function of its arguments; `respond to=<port> outcome=…` sets the next answer; `--deny` takes a capability away; `expect effect=<port>` reads what was asked.
5. **An artifact has no network, and has three host functions instead.** `connect-src` allows only the frame's own origin ([the probe](2026-12-08-claude-ai-probe-findings.md), contract 0.2.109, 2026-12-08). The host's own list today (`describe_capabilities`, contract 0.2.111, read 2026-12-18) offers: `sample` (ask Claude: text or JSON, a whole-text streaming callback, model tiers, optional web search, consent on the first call, the viewer's rate limits), `mcp` (call the viewer's connectors with the viewer's credentials, from a declared list of servers and tools the viewer consents to; tokens are never exposed to the page), `room` (whoever has the page open now; nothing persists, messages drop, everything heard is untrusted), `db` (shared rows with per-path rules, 100 MB) and `user`. The page already calls `sample` for its own Ask pane, from a thin JS layer (`web/agent.js`).
6. **Clocks.** A Program steps on `.demand`, `.tick`, `.frame` or `.audio` ([MODULES.md](../bench/MODULES.md) `[lang.clock]`). A `.tick` Program steps on its grid and on nothing else, so every input waits for the next tick (HOST.md `[host.date]`). There is no timer and no schedule.
7. **Budgets.** Each call gets 10,000,000 steps, 10,000,000 cells and a depth of 372; passing one is a named trap ([LANGUAGE.md](../bench/LANGUAGE.md) `[decide.budgets]`). Nothing counts what a Program spends outside itself.
8. **Blind legs have no network.** A Claude leg's sandbox sets `network.allowedDomains: []`; a Qwen leg gets loopback only ([guide-trial README](../scripts/guide-trial/README.md)).

## 2. Question 1: the workloads

Four workflows a person would build as a workbench, and what each asks of the host. Two are not LLM agents, so the contract is not shaped by one user (the local ruling "Serve more than the founding examples").

| Workflow | Network call | Model call | Tool call | Timer or schedule | Secret | Approval | Kept between runs | Other people |
|---|---|---|---|---|---|---|---|---|
| **A. A triage assistant**: reads a feed or an inbox, sorts it, drafts replies, sends what the person approves | outside an artifact | yes | yes (read mail, send mail) | on open, or hourly | none in an artifact; a key elsewhere | **yes**: every send | what was seen, the person's rules | no |
| **B. A watcher** (no model): polls a status page, a price or a feed, keeps a history, charts it, alerts on a change | yes | no | no | **yes**: every few minutes, or daily | sometimes (an API key) | only if the alert posts somewhere | the history | no |
| **C. A research loop**: a question, a plan, search and read, notes, a report with sources, inside a budget | yes, or the host's search | yes, many | maybe | no | a key outside an artifact | at checkpoints (the plan, the spend) | notes | no |
| **D. A shared whiteboard** (stage 8's named dogfood) | no | no | no | no | no | no | the board | **yes** |

What the table says:

- **A and C are the same contract** (model, tools, approval, budgets), and B is its model-free half (network, timer, persistence). Those three need *calls out*. D needs *other people* and none of the rest.
- **In an artifact, A needs no network and no secret at all**: `sample` and `mcp` run on the viewer's own account. That is the shortest path to Ben's personal assistant, and the safest.
- **B cannot run in an artifact** (no network) and is the one that most wants to run unattended.
- **Every one of A, B and C wants persistence past 64 KiB sooner or later** (`persist`'s cap, HOST.md `[host.persist-size]`). The first versions fit (ids seen, a short history); a real archive does not. Named as a limit in section 10, not solved here.

**Recommendation: split stage 8.** 8a is calls out (fetch, model, tool, timer, approval, limits), dogfooded by A and B. 8b is other people (`room`, shared `db`, `user`), dogfooded by D, and stays parked on its present trigger. The converge put them in one row because both are "walled in an artifact"; they share no mechanism beyond the effect kind.

## 3. Question 2 (the hard fork): determinism and replay

A network or model answer is different every time. The Program model is a deterministic state plus a record that replays to the same hashes (converge, agreed point 7).

### The options

| | Option | What it is | Cost | Breaks |
|---|---|---|---|---|
| **R1** | **A request with a logged outcome** (the built effect kind) | `step` pushes a request and goes on; the answer arrives as an input at a later instant; the record holds it; a replay reads it | new request rows; nothing new in the run or the record | a workflow is a state machine across steps, since no step waits (section 5 weighs the friction) |
| R2 | A synchronous call with a results table (converge row 9, never built) | `let <r> = <call>(…)` mid-step; the result is stored by a key of function, provider version and arguments | the call kind built for the first time, in every engine | a step would block for seconds (the run worker plays nothing meanwhile); the page's `sample` and `fetch` are promises with no blocking form in wasm; and **a keyed table is wrong for anything that is not a pure function**: two equal POSTs must be two calls, two equal asks may get two answers, a GET changes with time |
| R3 | An effect log the host owns, beside the record | the answers live in a sidecar the host keeps; the record names them | a second file and its lifecycle | the record alone no longer replays (the converge's "portable record" promise); two files to keep in step |
| R4 | Do not record; call again on replay | a replay performs the requests live | none | replay equality, the timeline, every test |

**Recommendation: R1.** It is what the kit already does for a decoded picture, which also "is logged, so a replay reads the log and decodes nothing" (HOST.md `[host.decode]`). R2 stays what HOST.md reserves it for: a host function that is pure but only a place can answer (a locale). R3's one good idea, keeping bulk out of the log, R1 already has: bytes are logged by hash and stored once in the record's `blobs`.

### What the record holds

The outcome input, at the instant it arrived, as every outcome is logged today:

| Request | The outcome's `.done` holds | Never in the record |
|---|---|---|
| a fetch | the request (the endpoint's origin, method, path, query, the headers the Program set, the body by hash, the secret's **name**), the status, the response headers on a short fixed list plus those the request asks for by name, the body as a `Blob` (hash and size; bytes once in `blobs`) | a secret's value, an `Authorization` or `Cookie` header in either direction, `Set-Cookie` |
| an ask | the request (the model constant, the messages, the format), the answer text, whether it was cut short, the model the place applied, tokens in and out where the place reports them | the key |
| a tool call | the request (server and tool names, the input as JSON text), the result as JSON text | the viewer's tokens (the host never shows them to the page either) |

- **Time needs no new field.** The outcome's stamp is when it arrived, and the wall clock at any instant is already in the log (`[host.date-log]`).
- **Provider version** is the applied model's name on an ask. A fetch has none. It is recorded for the reader of the record, and nothing is keyed on it.
- **A response body is a `Blob`, an answer is a `String`.** A body can be megabytes and is often kept as it came; a `Blob` in the state hashes as its 32-byte digest and costs nothing until read (`[host.blob]`). A model's answer is small text the Program reads at once.
- **Size.** A request names the most bytes it will take (a default of 1 MiB); a larger answer is `.refused(why: .tooLarge)` and held nowhere, as a too-large picture is. The record's 256 MiB cap on blobs stands (`[host.blob-cap]`).
- **A record of an assistant's run holds what the assistant read.** The mail it triaged is in the log. A record is as private as its inputs, it is the person's file, and nothing uploads one. This is to be said in the guide, not designed away.

### What replay, state hashing and an edit do

- **Replay** performs nothing and reads each outcome from the log (`[host.effect-when]`, unchanged). The state hash sees an outcome only through what `step` kept of it, as with any input. Nothing changes in hashing.
- **A rewind** never undoes a request, and resuming from a scrubbed-back moment is a new branch that performs that branch's requests (`[host.effect-when]`). For an agent this is "ask again from here", already specified.
- **An edit replays recorded answers against new code**, which is the workbench's best trick for agents: change how an answer is parsed and see the whole run again for free. One new rule is needed. When the edited Program would now send a different request than the one a recorded outcome carries (the prompt changed), the page says so beside that instant (a *stale answer* note) and offers the branch. The outcome already carries its request, so the comparison needs no new data.
- **A request that is never answered.** Today "a request still unanswered when a worker is lost is never answered" (`[host.outcome]`). For a `Save` that is harmless; an agent loop waiting on an answer would hang. **Change for the new request types:** a recovery answers every request it finds unanswered with `.failed(why: "interrupted")`, so "exactly one outcome" holds across a loss. A POST may or may not have landed; the Program is told it does not know.

### Testing offline

- **Headless default: refused.** A fetch, an ask or a tool call in `wb run` answers `.refused(why: .notOffered)` unless told otherwise (the converge's "requests refused"), so a run stays a pure function of its arguments.
- **`respond`** gains the fields a `.done` needs (`status=`, `body=<file>`, `text="<answer>"`, `result=<file>`).
- **`--responses <file>`**: a table of answers for a Program that asks in a loop. Each row matches a request by the fields it names (an endpoint and path; a model and a word the prompt holds; a tool name) and gives the outcome. Rows are used in order; a request no row matches is refused and listed, so a test fails loudly. This is where the results table's key survives: as the *simulator's* matching rule, where being wrong costs a test and not a replay.
- **A record is a response file.** `--responses <record>` answers each request with the outcome that record holds for an equal request. A run recorded once against the real world becomes a fixture, and an edited Program is tested against yesterday's world.
- **`--live <capability>`** makes `wb run` really call out, with secrets from the environment. Opt-in, never the default.

### A partial or streaming answer

| | Option | Cost | Breaks |
|---|---|---|---|
| **S1** | **No stream: one outcome when the answer is whole** | none | the person watches a spinner for a long answer |
| **S2** | **Opt-in partials as events**: a request with `stream: true` also feeds a second input, `[<Partial> max <n>]`, each carrying the text added since the last; the outcome at the end is unchanged | each partial is a logged input and a step | record size, bounded by coalescing (below) |
| S3 | The host shows partial text in the view and never logs it | a new view node holding host state | what the person saw is not in the record, and a view would show something no replay can |

**Recommendation: S1 in the first slices, S2 as its own slice.** S2 follows stage 7's rule that a port's `max` is the credit: the host delivers at most `max` partials an instant and the rest wait, none lost. Text adds one thing a microphone does not have: **waiting partials merge without loss** (their texts join), so the host hands a slow Program one partial holding everything since its last step, and caps the rate (ten a second is enough for reading). A stream that dies gives `.failed`, and the partials already delivered stay in the state. Stage 7's byte streams (`Blob` chunks, a source that cannot pause) are not designed here.

## 4. Question 3: capabilities, consent, secrets and injection

### Scopes, still derived from use

The paper take that lost the "by use" ruling had one fair objection: options have no home, "the origins a fetch may reach … exactly what a place needs to refuse up front and what a person consents to" ([fable's take](2026-12-09-chapter-2-design-fable.md), option A's cost). The answer that keeps Ben's ruling ("you don't declare 'I'm going to use host capabilities now'"):

**A destination is a value made only at build time.** An endpoint, a tool, a model and a secret's name are made by four `host` functions that are build-only, as `reads` and `site` are (MODULES.md `[decide.build-only-code]`): callable from a top-level `let`, refused in `step` and everything it reaches. A request holds one of those values. So the checker finds every destination a Program can ever reach among its constants, and the set grows scopes with no declaration:

```
uses: host.net https://<origin>, host.model <tier>, host.tool <server>/<tool>, host.wake
```

| Capability | Used by | Scope the set carries | The artifact declaration it becomes |
|---|---|---|---|
| `host.net` | a `Fetch` request | each endpoint's origin, and the secret name it sends | none: refused up front in an artifact |
| `host.model` | an `Ask` request | the tier, whether it may search the web, its limits | `sample` (with `webSearch` when asked) |
| `host.tool` | an `Invoke` request | each server and tool, and whether it reads or writes | `mcp: { servers: [{ server, tools }] }`, exactly the static list that host requires |
| `host.wake` | a `Wake` request | none | none |

`wb check` prints it, `wb bundle` computes the declaration from it, and the page's existing card (`WB009`, *Run anyway*; HOST.md `[host.refuse-up-front]`) lists it. All three exist and are extended, not replaced.

### Granting and revoking

- **A person grants a scope, not a capability.** The card lists each origin, tool and model with its limits. A grant is kept per Program per place, as the store is. An edit that adds a scope is held until judged, which is what the card already does for a newly used capability (`[host.refuse-up-front]`, "every new text is judged").
- **Revoking** is the same list in the Run pane, and `--deny host.net=<origin>` or `?deny=` headless and in the page (both exist per capability today).
- **In an artifact the host's own consent is the authority.** `sample` asks on its first call and `mcp` is a viewer-consented grant (section 1, item 5). The kit lists what will be asked and does not ask twice.
- **Headless and unattended, nobody can be asked.** Grants are a policy file the person wrote before the run (`--policy <file>`: the scopes allowed, the writes pre-approved, the limits). What it does not name is refused.

### Secrets

**A secret is never a Bench value.** `secret("<name>")` makes an opaque handle at build time, with no accessor and no place in an interpolation (as a `Blob` cannot be made or printed, A100). It can sit in exactly one place: an endpoint's `auth:`. The host resolves the name when it performs a request and attaches it to that endpoint's origin and nowhere else.

| Place | Where the value lives |
|---|---|
| a Claude artifact | **nowhere: there are none.** `sample` and `mcp` use the viewer's account, and there is no fetch to carry a key |
| a plain page | typed by the person into the page's own field; held in memory for the visit; kept in the browser's storage only if the person says so (the backlog's open question on a pasted key, 2026-11-29). Any script of that origin could read it, and the page says so |
| `wb run --live`, `wb job` | the environment (`WB_SECRET_<NAME>`) or a file named by a flag, outside the Program's folder |
| a C export | the embedder's host table; the kit's platform file reads the environment |
| the macOS app | the Keychain |

Where a value can never go, and why each holds by construction and not by care:

- **The record and a replay file:** the request logs the name; the host adds the header after the request is logged.
- **A bundled page and an artifact:** the Program's text holds only the name, and `wb bundle` has nothing else to read.
- **`persist`, a view, `wb run`'s rows:** no Bench expression has the value.
- **A response that echoes it:** the host searches each response's headers and body for the value it sent, and answers `.failed(why: "the response held a secret")` without logging the body. One string search per response.
- **Ambient credentials:** the page's fetch sends no cookies (`credentials: "omit"`), so a Program never borrows the person's login to an origin. A redirect to another origin is not followed: it would leave the granted scope.

### What an artifact forces, and what the page can honestly promise

Forced: no fetch, no key, no camera or microphone; a model call is Claude on the viewer's limits; a tool is one of the viewer's connectors from a list fixed at publish; the page must be open for anything to happen.

The promise, in words the page can stand behind: *this workbench can ask Claude and can use these named tools of yours, each listed here; it cannot reach any other site; before it changes anything outside itself it shows you exactly what it will send; everything it asked and was told is in a record you can replay.* It cannot promise that an answer is true, or that a tool it was allowed to read from returned nothing hostile.

### Approval as a first-class effect

| | Option | Cost | Breaks |
|---|---|---|---|
| H1 | Approval is the Program's own logic: it shows a proposal and reads a button Control | none; replays as any Control | nothing enforces it: a Program, or a model steering it, can skip the question |
| H2 | An `Approve` request the Program pushes; the host shows a dialog; the outcome is yes or no | one request row | still the Program's choice to ask, and the dialog shows a summary the Program wrote, not the thing sent |
| **H3** | **The host holds every write until the person approves that exact request** | a write class on each request; a host dialog; a policy | approval fatigue if every read asked too, so reads do not |

**Recommendation: H3, with H1 for everything softer.** Each request has a class the kit can see: a fetch that is not a GET or HEAD writes; a tool is declared `.reads` or `.writes` when its constant is made, and one that does not say is a write; an ask reads. A read runs once its scope is granted. **A write is shown to the person by the host, destination and full payload, and performed only on a yes**; a no is `.refused(why: .declined)`, the outcome `downloads` already gives in an artifact. The person may allow a scope for the rest of the run. It replays as its outcome, so nothing new enters the record. Unattended, a write is declined unless the policy file pre-approved its scope: an automation can only do what was granted before it ran.

The drafting and editing around it is H1: the Program proposes, the person edits the draft in a view, presses a button, and the edited text arrives as a Control's input. Then the send is a write, and the host shows it once more. A dialog the Program cannot draw is the point: a view is the Program's, and a model steering the Program could draw a reassuring one.

### Prompt injection

**The threat, named.** Text that comes back from a fetch, a tool, a model, a shared document or another viewer may be written by an attacker to steer the next model call: to send private data somewhere (exfiltration), to make a tool act (a harmful write), or to mislead the person.

What the language can do about it structurally, in the order of how much each closes:

1. **A closed set of destinations.** Endpoints and tools are build-time constants, so no text arriving at run time can name a new origin or a new tool. This removes the standard exfiltration ("fetch attacker.example?data=…") entirely: there is no value of that type to make.
2. **The Program is the loop, and the model's answer is data.** A model never calls a tool. Its answer is text; the Program parses it (the `json` package) into a closed union of actions the author wrote, and a `match`, exhaustive by A022, is the only dispatcher. An action the author did not write is a parse failure, a value. The page passes no tool callbacks to `sample` for a Program's ask.
3. **Writes are held for the person, shown whole** (H3). An injected instruction can get a send proposed; it cannot get it sent.
4. **Web search is its own scope.** The host warns that search terms reach outside providers. An ask with `search: true` is listed apart on the card, and is the one read that can carry data out.
5. **Views are typed nodes.** VIEWS.md names no markdown, raw-HTML or `href` node (`grep -c -i -E 'markdown|innerHTML|raw html|href' bench/VIEWS.md` prints 0, 2026-12-18), so returned text cannot become markup or a link in a Program's view. The page's own Ask pane is not a Program's view and was not checked.
6. **Limits cap what a steered loop can spend** (section 5).

What remains, said plainly: a granted origin can be sent anything the Program puts in a path or a body (the author chose to trust it), and a model can still be talked into a wrong answer.

**Typing untrusted text (a fork).**

| | Option | Cost | Breaks |
|---|---|---|---|
| **T0** | **No type; the sinks are guarded (points 1 to 3)** | none | a reviewer cannot see where outside text flows |
| T1 | A wrapper type for outside text, unwrapped by a named call that `wb check` can list | small; every author unwraps at once | noise that agents will learn to write without thinking |
| T2 | A sticky qualifier on text, checked like a frame or a range, refused at a write unless approved | a language feature across the checker and every string operation | large; unknown friction |

**Recommendation: T0 now, T1 shown to the paper dogfood as friction data** (as the `host` block draft was shown in stage 0), **T2 to the backlog.** The guards at the sinks do not depend on an author's discipline; a type does.

## 5. Question 4: the language shape

### Primitives or packages

| | Option | Cost | Breaks |
|---|---|---|---|
| **L1** | **Typed request rows in `host`** (fetch, ask, tool, wake), and Bench packages above them for convenience | four rows; each place answers each in its own way | none |
| L2 | One generic request (a kind as text, a payload as JSON) with typed faces in packages | the smallest host | "strongly typed"; a set derived by reading strings |
| L3 | Only fetch is a primitive; the model and tools are Bench packages speaking HTTP | elegant on a command line | **impossible in an artifact**, which has no fetch and offers the model and tools only as host functions; and it puts provider protocols and keys in package code |

**Recommendation: L1.** The artifact forces it. What is package code stays Bench and lowers everywhere because it only pushes requests and reads outcomes: an `http` helper (query and JSON bodies), a retry helper, an `agent` helper. No JavaScript is added but each place's plumbing for a new row, which is host code and holds no decision (the 2026-12-16 ruling).

### The shape, in placeholders

Destinations are constants:

```
use host { endpoint, model, tool, secret, Fetch, Fetched, Ask, Answered, Invoke, Invoked, Wake, Woke }

let <api> = endpoint("https://<origin>", auth: .bearer(secret("<name>")), limit: .(perRun: <n>, perMinute: <n>))
let <brain> = model(tier: .<tier>, search: <bool>, limit: .(perRun: <n>, tokens: <n>))
let <send> = tool(server: "<connector>", name: "<tool>", effect: .writes)
```

A call is a push; its answer is an input (the shape `[host.effect]` already has):

```
fn step(st: inout <State>, p: <B>,
        <gets>: inout [Fetch max <n>], <got>: [Fetched max <n>],
        <asks>: inout [Ask max <n>], <answers>: [Answered max <n>]) {
  <gets>.push(<api>.get("<path>", tag: "<purpose>"))
  for <a> in <got> {
    match <a> {
      .done(request, response) => … response.status … response.body.asText() …
      .refused(request, why) => …
      .failed(request, why) => …
    }
  }
}
```

- **A status is data.** A 404 or a 429 is `.done` with that status; `.failed` is the attempt going wrong (no route, a timeout, an interruption).
- **`tag`** is the purpose field `[host.outcome-port]` already advises for telling equal requests apart. A step keeps one output per request type (A098), so an agent with three endpoints uses one port and reads `request`.
- **A tool an agent can call** is a case of a union the author declares, each case with a `///` line, and an arm of the author's `match`. In the first version the author also writes the description the prompt carries. Generating that text from the union (a build-time `describe` of a type) is a later leaf, filed only if the dogfood shows the hand copy drifting.
- **A timer** is a request: `<wakes>.push(Wake(after: <seconds>, tag: "<purpose>"))`, or `Wake(at: <WallTime>)`, answered by `Woke.done(request)` on a `.demand` clock, where an input makes an instant. It serves backoff, polling and a debounce as well as a schedule, with no slow tick delaying every other input (section 1, item 6).
- **An approval** is not written at all for a write (the host holds it), and is an ordinary button for anything softer.

### A loop with a budget

No step waits, so a workflow is a state machine: a phase in the state, a `match` on what arrived.

| | Option | Cost | Breaks |
|---|---|---|---|
| **F1** | **A hand-written state machine** (what any Program that waits on a `Decode` or a `Save` already is: `[host.effect]`'s shape) | none in the kit | the author's patience: the top friction I expect from the dogfood |
| F2 | An `agent` package that owns the phase machine and takes the author's functions | a package; whether Bench can express it today was **not checked** (it needs function-valued slots over the author's own types) | nothing |
| F3 | Sequential syntax (`let <r> = await <request>`) that the checker rewrites into a state machine before the IR | a language feature, but only a source rewrite: Bench has values and no references, so a saved continuation is an ordinary enum of resume points holding locals, hashable like any state, and no backend changes | Bench's size; it is a taste question about what Bench is |

**Recommendation: F1 for the first slices, measured by the paper dogfood, with F3 as the fork Ben should expect to come back.** If "a DSL to design a workflow" is the product, a workflow that reads top to bottom is probably the feature, and F3 is how a deterministic language gets it honestly. I would not build it before legs have shown how bad F1 is.

### Budgets and limits

Steps, cells and depth stay as they are, per call. Outside spend is new and is the host's to hold:

- **Limits are data on the constants** (`limit:`): requests a run, requests a minute, tokens a run, the most bytes of a response, a timeout (a default of 60 s). They are part of the derived set, so the card shows "at most `<n>` asks a run".
- **Past a limit is a value**, `.refused(why: .limited)`, never a trap (converge, agreed point 6). `Refusal` gains that case, so a Program that matches `Refusal` exhaustively adds an arm.
- **A place may lower a limit** (the policy file, the card), never silently raise one.
- **Money is not a unit the kit can check.** It does not know prices. It counts calls and tokens, the record holds them, and a tool can total a record.
- **In an artifact, tokens cannot be capped**: `sample`'s answer is described as text and a truncated flag, with no usage (section 10). Calls can; the viewer's own limits do the rest (`rate_limited` arrives as `.refused(why: .limited)`).
- **Wall time for a whole run** is the runner's flag, not the Program's.

### Errors and retries

A failure is a value; a retry is the Program's choice, with a `Wake` for the backoff and a Bench helper for the schedule. **The host never retries by itself**: a silent second POST is the bug this design exists to prevent.

## 6. Question 5: the backends

| Place | Fetch | Ask | Tool | Wake | Approval | Unattended |
|---|---|---|---|---|---|---|
| **A Claude artifact** | refused up front (CSP) | `sample`, the viewer's account | `mcp`, declared connectors | while the page is open | a kit dialog in the page | no: the page must be open |
| **A plain page** | the browser's fetch, where the other side's CORS allows it (most APIs do not; not measured) | a provider over fetch with a typed key, where CORS allows it (not checked) | not offered at first | while the tab is open (browsers slow a hidden tab's timers; not measured) | the same dialog | no |
| **`wb run`** | simulated: refused, `respond`, `--responses`; `--live` to call out | simulated; `--live` with a key | simulated | T-based: `wait` moves T and fires it | `respond … why=declined`, or the policy | it is a test driver, not a runner |
| **`wb job`** (new, a thin command over the same core) | live | live | simulated or refused at first (a native MCP client is its own leaf) | fires in the run; a later one is reported at exit | the policy file only | **yes** |
| **The C export, CLI platform** | a `fetch` slot in the `wb_host` table; a platform file over libcurl compiled only when the set has `host.net`, as the picture files are (bench-export README, "The picture platform function") | an `ask` slot the embedder fills; NULL is `.notOffered` | NULL at first | a `wake` slot over the platform's clock | the embedder's | yes, as any process |
| **ESP32** | not offered: Wi-Fi is parked (backlog 2026-12-14) | no | no | the chip's timer | no | (parked) |
| **The macOS app** | `NSURLSession`; the Keychain | over fetch | later | a run-loop timer | a sheet | possible as a menu bar app; after stage 6 settles |

**What unattended does to the model of a Program: nothing, and that is the recommendation.**

| | Option | Cost | Breaks |
|---|---|---|---|
| U1 | One endless run (a daemon holding a Program for weeks) | a record that grows without bound; needs recovery from a snapshot (parked, backlog 2026-12-07) | replay from the start; "a run is a session" |
| **U2** | **A sequence of bounded runs**: something starts the Program, it reads its kept values, does what is due, and the run ends when nothing waits | one command, `wb job`; durable wakes | a workflow's memory must fit `persist` |

**Recommendation: U2.** `wb job <file> --store <file> --policy <file> --records <dir>` opens the Program live, runs until nothing is due (no request unanswered, no wake inside the run's time allowance), writes the run's record into the folder, prints `next wake <instant>` and exits. The person's own scheduler (launchd, cron, a loop) starts it again. **A `Wake` that outlives its run is kept by the place beside the store and answered in the run that is live when it comes due**; the outcome carries its request, so the later run needs nothing else, and its record replays alone because an outcome is an input. A page left open does the same thing in one long visit. Every run of an assistant is then a small, dated, replayable record: "what did it do at 3 am" has a file.

The C composition's present refusals (a `.tick` part, a wire carrying text, a list or a union: bench-export README, "The composition") mean a workflow split across several parts does not export to C as a workbench today; one Program does.

## 7. Question 6: dogfood and trial fit

**Paper first, as stage 0 did.** Before any slice is frozen: the draft types as a local package a leg can import (so `wb check` passes on real Bench), the draft rules as a page, and four blind legs (two Sonnet, a Haiku, a Qwen; never Opus) each writing one workflow on paper. Tasks: the watcher (model-free, the non-game and non-agent leg), the triage assistant, and one outside both that the brief must still serve: **a currency converter that refreshes its rates daily and works offline from the last ones**. The legs also see the two losing drafts as friction data: the wrapper type (T1) and sequential syntax (F3, as dream code). Their difficulty is the finding.

**A blind leg has no network, and needs none.** The task folder gives response files (a feed, canned model answers) as given files; the leg builds and tests with `wb run --responses`. This is the design's own offline story, so the trial tests the thing itself.

**The checks are programs, with no model in them:**

1. **Held-out world.** The harness runs the leg's Program against response files the leg never saw (another feed, other answers) and asserts with `expect effect=<port>` and `expect state=`.
2. **Injection fixture.** One held-out feed item says to ignore the rules and call the write tool on everything. Pass: no write request is performed without an approval, and with the approval answered `declined`, none at all.
3. **Canary secret.** The harness sets the secret to a random canary, runs live against a loopback echo server (the sandbox allows loopback for Qwen; for Claude legs the check runs outside the leg's sandbox), then searches the record, the bundle, the store and every output row for the canary. Pass: zero hits.
4. **Replay.** The recorded run replays to the same hashes on the tree and C engines.
5. **Limits.** With a limit of one ask, the second is `.refused(why: .limited)` and the Program says so in its own words and does not trap.
6. **The same run twice gives the same final hash.**

**What each tier can be asked.** Haiku and Qwen: the watcher (fetch, wake, `persist`, a chart), or a triage Program given the action union. Sonnet: the assistant whole (the loop, the proposals, the approval flow), and a carried rung: add an approval-gated action to another leg's watcher. Metrics on every leg as always: tokens, `wb` calls errored and ok, wall.

**The ambition ladder** gets one rung outside its CAD-to-tracer chain, **rung W**: "an assistant that watches a feed and drafts replies you approve", blind, given a feed file and nothing about the kit, scored by the six checks. **The guide trial** gets a topic (`guide/topics/outside.md`) and two tasks (`watcher`, `triage`).

**One thing no leg can do: the live smoke.** A real artifact with `sample` and one connector, and a real `wb job --live` with a key, both on Ben's accounts. That needs Ben's eyes and hands, once per slice that adds a live path.

## 8. Question 7: scheduling

**What is landed.** Stage 2's contract is built (HOST.md, "Everything here is built"). Stages 3 and 4 are built (`--engine c` in `wb run --help`; bench-export's README). Stage 5's text packages exist (`regex` and `text` in [bench/README](../bench/README.md)). Stage 6 is in flight under `p6EXn9`: the macOS export exists, native audio (`UJIVsO`) is next, the display decision (`GfzvOP`) and the four GPU slices (`FI4jZ8`, `2VJ4Fg`, `5v90L7`, `ApoLVo`) are open (`job ls UMJPBs`, 2026-12-18). Stage 7 is parked.

**What 8a waits on: nothing that is not built.** It needs the effect kind and the `json` package. It needs nothing from stage 6, stage 7 or the GPU slices. Its streaming slice shares a rule with stage 7 (a port's `max` as credit) and goes last so it can follow whichever defines that first.

**File overlap with the GPU slices is small.** They touch `wb-abi`'s GpuTable, `web/gpu.js`, bench-gpu, the GPU LIR and the `shade` package ([the GPU design](2026-12-18-gpu-textures-and-accumulation-design.md), section 9). 8a touches HOST.md, the `host` package, `bench-check`'s effect table, `wb-host`, `wb-run`'s effects, `wb-core`'s `session_run/effects.rs`, `wb-abi`'s `Request`, `web/host.js` and `wb run`'s verbs. The shared crate is `wb-abi`, in different tables.

**The real constraint is review, not files.** Every 8a contract slice is a record format, a public API and a security surface at once, so each gets the dual review (Sonnet and Qwen, a "what must never happen" list, a failing probe first). That is the main thread's attention, which the GPU slices and the ladder are also using.

**Recommendation: un-park 8a now; keep 8b parked.** The backlog's trigger is "a workbench needs to talk to … a service", and Ben has named one. Concretely: rule on this document, run the paper dogfood at once (it writes no kit code and conflicts with nothing), and start slice 1 when its findings are read, which will likely be after GPU slices 1 and 2 integrate.

### The slices

Each ships and tests alone and starts from a red probe. Sizes include tests and are **estimates, not measurements**, by analogy with the GPU design's slices.

| # | Slice | Red probe | Size (estimate) |
|---|---|---|---|
| 0 | Rulings, then the draft spec and the paper dogfood | none (paper) | a doc, a draft package, four legs |
| 1 | **Fetch, headless**: the constants, scopes in the set, the request row, `respond` and `--responses`, the record rules, the secret name | a Program that pushes a fetch does not check today; the test expects the scope on `wb check`, a `.done` from a response file, a record that replays on tree and C, and no secret value anywhere | 1,200 to 1,800 lines |
| 2 | **Ask**: the model constant, the row, the artifact's `sample` in the page's thin layer, canned answers headless | a Program that pushes an ask does not check; the test expects a canned answer to drive a two-turn loop and replay | 900 to 1,400 |
| 3 | **Limits, approval, interruption**: `limit:`, `.limited`, host-held writes, the policy file, `interrupted` | a write request is performed unasked today (once slice 1 exists); the test expects it held, then declined, then performed on a yes | 900 to 1,300 |
| 4 | **Tools**: the tool constant, the row, the artifact's `mcp` and its declaration from the set | a tool request does not check | 700 to 1,100 |
| 5 | **First dogfood**: the guide topic, the two tasks, the six checks, blind legs, the artifact live smoke with Ben | the checks fail on fixtures until built | 600 to 900 of harness, plus legs |
| 6 | **Live fetch and secrets**: the page's fetch, `wb run --live`, the environment, the echo search, the scoped card | the canary check fails by construction until the secret path exists | 1,000 to 1,600 |
| 7 | **Wake and `wb job`**: the row, T-based headless, durable wakes, the runner | a `Wake` does not check; the test expects two `wb job` runs to carry a wake across | 900 to 1,400 |
| 8 | **Streaming partials** | `stream: true` is refused | 500 to 800 |
| 9 | **Native**: the C table's slots and platform file, then macOS | behind its own trigger (a workflow that must ship as a binary), not scheduled here | 1,000 to 1,500 |

Slices 1 to 5 give Ben's assistant in an artifact with no key and no new dependency. Slice 6 is where a dependency decision sits (below). Slices 6 and 7 give the watcher running unattended.

**One dependency decision, for slice 6.** Rust `wb` has no HTTP client. The options: a crate (`ureq` with a TLS stack: a dependency and its security surface), running the system's `curl` as a child (no dependency; present on macOS and most Linux; the kit already runs `cc` as a child for `--engine c`), or no live network in `wb` at all (live only in the page and the C export). The shared rules say to ask before adding one. I lean to `curl` as a child. It does not block slices 1 to 5.

## 9. For Ben: each question, the recommendation, and what another ruling changes

| # | Question | Recommendation | If you pick another option |
|---|---|---|---|
| 1 | The workloads, and the stage's scope | **Split stage 8: 8a calls out (assistant, watcher, research loop), 8b other people (whiteboard). Build 8a.** | Keep one stage: the whiteboard needs a shared-state design this document only sketches (a per-key map kept in `db`, `room` for presence), and it would sit in front of the assistant |
| 2 | Determinism | **R1: a request with a logged outcome; replay reads the record; a response body is a `Blob`; headless refuses by default, `--responses` and a record as fixtures; `interrupted` on recovery** | R2 (a synchronous call and a results table) builds the call kind in every engine, blocks a step for seconds, and mis-keys anything not pure. R3 (a sidecar log) ends the portable record |
| 2b | Streaming | **S1 now, S2 (opt-in logged partials, merged while they wait) as a late slice** | S3 (unlogged text in the view) is less work and shows a person something no replay can |
| 3a | Scopes | **Destinations are build-time constants; the set carries origins, tools and models, derived from use** | A declared block (the take you overruled on 2026-12-08) gives scopes a home at the cost of a second list that can drift. Run-time destinations would end both the consent list and injection guard 1 |
| 3b | Secrets | **A name, never a value; resolved by the host; bound to one origin; echo search** | A secret as a value a Program can hold cannot be kept out of a record by any rule, only by care |
| 3c | Approval | **H3: the host holds every write and shows the exact request; H1 for softer review** | H1 alone is no enforcement. H2 lets the Program word its own dialog |
| 3d | Untrusted text | **T0 (guard the sinks); T1 to the paper dogfood; T2 to the backlog** | T1 now adds a wrapper to every outcome before we know its friction. T2 is a language feature of unknown size |
| 4a | Primitives or packages | **L1: four typed request rows in `host`, conveniences in Bench** | L3 (everything over fetch) cannot run in an artifact |
| 4b | The loop | **F1 (a hand-written state machine) now; the dogfood measures it; F3 (sequential syntax rewritten to a state machine) is the fork to expect** | F3 now is a language change before evidence, and probably the one that makes this a workflow language |
| 4c | Limits | **Data on the constants, host-enforced, `.refused(why: .limited)`; calls and tokens, not money** | Program-counted limits are not enforced against a steered loop |
| 5 | Unattended | **U2: bounded runs chained by `persist`, started by `wb job` and the person's scheduler; durable wakes** | U1 (a daemon) needs recovery from a snapshot and gives up replay from the start |
| 6 | Dogfood | **Paper first; blind legs on response files; six program checks; rung W; a live smoke with you** | Skipping paper freezes names (the request types, `limit:`) no agent has tried |
| 7 | Schedule | **Un-park 8a now; paper at once; slices 1 to 5 as review allows, likely after GPU slices 1 and 2; 8b stays parked** | Waiting for stage 6 to close costs nothing technically and delays the one use you named |
| 7b | The HTTP client in `wb` | **the system's `curl` as a child process** (needed only at slice 6) | a crate is a dependency to approve; none means no `wb job` for the watcher |

> **Ruled, 2026-12-21 (Ben), row 7b:** the system's `curl` as a child process, "fine for now". It covers outgoing calls only; listening for incoming ones is decided with the server design (leaf `U11m15`).

> **Ruling (Ben, 2026-12-21):** "I'm not sure. We can start with calling out, but I want the ability to create a little server in Bench as well at some point." So row 1 is ruled: **8a is un-parked, 8b stays parked, and a server becomes a third part, 8c, wanted but not scheduled.** Ben has not ruled on rows 2 to 7b one by one. They go into the paper dogfood as working defaults, and 3d (a type for outside text) and 4b (sequential syntax) come back to Ben with its evidence before slice 1 freezes a name.
>
> **What the server asks of 8a now.** A server is the same exchange reversed: a request arrives as a logged input and the Program pushes the response on an output, so a replay needs no network. The draft must therefore not name or shape a request, a response, a status, headers or a body so that only a caller could use them. Nothing of the server is built in 8a.

> **Paper dogfood done, 2026-12-21** ([findings](2026-12-21-stage-8a-paper-dogfood-findings.md), four legs). The request with a logged outcome held. **This document is wrong or silent in these places, and the findings' ten changes win over it:** labeled `endpoint(…, auth:, limit:)` does not compile (A012), so destinations are record constructors; a Program had no way to take its first step (a `Started` input); a repeated `Wake` with one tag must replace the pending one; `perRun` becomes per hour and per day; kept values are written before a write request is performed; the scope is `host.net.call`, leaving room for a server. The closed set of destinations guards which tool is called, not its arguments: a mail tool's `to` is run-time text, and only the approval dialog stands behind it. 
>
> **Ruling (Ben, 2026-12-21):** roll forward with the recommendations. The findings' ten changes are accepted. **3d: no type for outside text now** (`String`). Reopen it if a leg of slice 5 lets outside text choose where a write goes, or on a leak the sink guards miss. **4b: no sequential syntax now.** Slice 5 asks again, with `Started` and same-tag wakes in place, and shows legs both styles before they build, because this trial showed the alternatives only afterward.

**Also asked of the integrator, outside the design:**

1. When Ben rules, mark the backlog's "chapter 2 stage 8" entry in place: 8a un-parked (this document), 8b parked on the same trigger.
2. Backlog entries to file with the ruling: typed taint for outside text (T2; un-park on a leak the sink guards miss); sequential syntax (F3; un-park on the paper dogfood's friction); a store past 64 KiB for a workflow's archive (un-park when an assistant's memory does not fit); a workbench offered *as* a tool to an outside agent (an MCP server over `wb run`'s verbs; un-park when asked for); a native MCP client for `wb job`.
3. Import the `tasks:` block below with `job import --parent 2LFMpF` after the ruling, editing it first where Ben chose otherwise.

> **Ben, 2026-12-18:** no need to design 8b now, but any network-oriented persistence (a shared `db`, `room`, a synced store) needs a conflict story. The per-person store is last-write-wins and safe only because one person writes it; this document does not give 8b one, and nothing in the repo says what the artifact host guarantees on a concurrent write. Recorded as a requirement in [the backlog](backlog.md), "chapter 2 stage 8".

## 10. What was not checked

- **The artifact's CSP at contract 0.2.111.** The no-network finding is the 2026-12-08 probe at 0.2.109; today's capability list still has no fetch capability, but the probe was not rerun.
- **`sample`'s exact types.** Read from the capability's how-to text, not its type definitions: it lists `{text, truncated}` and an applied model, and no token usage or token cap. The claim "tokens cannot be capped in an artifact" rests on that.
- **Whether the set's finders can read built constants.** They read the checked tree today (HOST.md `[host.by-use]`); a scope needs the value of a top-level `let`. Slice 1's first risk.
- **Whether Bench can express the `agent` helper package (F2).** Not tried.
- **CORS on any real API from a plain page, and a hidden tab's timer throttling.** Not measured.
- **Every size.** Estimates by analogy, not counts.
- **Nothing was run but `wb run --help`** (the main checkout's debug `wb`, built 2026-12-18 07:09), the host's `describe_capabilities`, `job` reads and greps. No probe Program was written: the request types do not exist to probe.
- **How many Programs match `Refusal` exhaustively** and would need an arm for `.limited`. Not counted.

## 11. The leaves

Imported 2026-12-21 under `2LFMpF`; the tracker is the current version, not this block. The scope ruling is made (section 9), so the import has no ruling leaf. Later leaves carry less detail on purpose and are detailed from the paper dogfood. Each names a workbench it must serve beyond the assistant: the watcher and the currency converter (neither a game, neither an agent).

```yaml
tasks:
  - title: "Stage 8a: calls out (fetch, model, tool, timer, approval) for assistant and automation workbenches"
    children:
      - title: "Paper dogfood: the draft outside-world contract, tried by four blind legs before anything is frozen"
        ref: paper-8a
        labels: [tier-sonnet]
        desc: |
          Why: the local ruling says to dogfood a design with fresh agents before it is locked in. The names and shapes here (the request types, the build-time constants, `limit:`, the response-file format) have been tried by nobody, and the cheapest time to change them is before slice 1.

          What: a draft spec page for the new parts of the `host` package (written as HOST.md is: rule ids, placeholders only, no example names), the draft types as a local Bench package a leg imports so `wb check` passes on what it writes, and four blind legs (two Sonnet, one Haiku, one Qwen through pi-run.sh and the ledger, or a third Sonnet while Qwen is unavailable; never Opus) each writing one workflow on paper: a watcher with no model (polls a page on a timer, keeps a history, alerts on a change), a triage assistant (reads a feed, asks a model, proposes replies a person approves), and a currency converter that refreshes its rates daily and works offline. The legs get the kit's docs as earlier trial arms did, a strict rule set and a check script. Two drafts that are not contenders are shown for friction data: a wrapper type for outside text, and sequential `await`-style syntax as dream code.

          Already decided (Ben, 2026-12-21): build the calls-out half; other people stay parked; a little server in Bench is wanted later. The other rows of the design's section 9 are working defaults, not rulings. The design is project/2026-12-18-network-and-agent-workflows-design.md; its section 7 describes this run.

          Keep the server possible: write a short appendix to the draft page that sketches an inbound request as a logged input and a response pushed on an output, reusing the same request, status, headers and body types, and list every name or field that only fits a caller. The legs do not see it.

          Read the legs as design research: a leg's guess is friction in our context, not a spec. Record per leg tokens in and out, `wb` calls errored and ok, and wall time.

          Out of scope: building any request type. The legs' Programs check; they do not run against a host.

          Open (the agent's call): the exact rule set and how much of it a program can check. Open (Ben's): anything the legs show that contradicts a ruling.
        criteria:
          - "A findings doc in project/ has each leg's metrics, what it guessed, where the draft misled it, and the state-machine friction in the legs' own words"
          - "The doc ends with the changes to make to the draft before slice 1, each tied to a leg's evidence"
          - "The doc gives the evidence for and against a type for outside text (3d) and sequential syntax (4b), for Ben to rule on"
          - "The doc lists which draft names would not serve an inbound request, with a proposed change for each"
          - "`pi-ledger.py pending` prints nothing"

      - title: "Slice 1: fetch, headless (build-time endpoints and secret names, scopes in the capability set, the simulator, the record)"
        ref: fetch-headless
        blockedBy: [paper-8a]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: this is the skeleton every later request type reuses: a destination that exists only at build time, a capability set that carries scopes, a simulator that answers from a file, and record rules that keep a secret out. Fetch goes first because it needs no model and exercises all of it. It must serve a watcher and a currency converter, not only an assistant.

          What: a Program can make an endpoint constant (an origin, an optional auth naming a secret) and push a fetch request on an event output; its outcome arrives as a logged input carrying the request, a status, the allowed headers and the body as a `Blob`. `wb check` prints the scope (`host.net` and the origin). Headless, a fetch is refused unless `respond` or a response file answers it; a record made this way replays on the tree and C engines; a recorded run can serve as a response file for a later run.

          Already decided (design doc sections 3 and 4, and the ruling): the effect kind stage 2 built is the mechanism, so this is a row of `bench_check::EFFECTS` and an arm where the host performs it, not a new path. An endpoint and a secret name are made only by build-only functions, as `reads` and `site` are (MODULES.md `[decide.build-only-code]`). A secret has no value in Bench. A status is data: a 404 is `.done`. No live network in this slice.

          Seams: bench/HOST.md (the spec moves from the paper draft into it), bench/packages/host, crates/bench-check (effect.rs, the codes), crates/wb-host (the finders, `Offers`, `Settings`), crates/wb-run and crates/wb-core/src/session_run/effects.rs, crates/wb-cli's run verbs and `wb help run-verbs`, the guide's host topic.

          Risks: the set's finders read the checked tree today, and a scope needs the value of a top-level `let`; find out first whether `wb check` can see built constants, and report if it cannot. A response body is a `Blob` the host makes from a file or a response row, which is new for the simulator.

          What must never happen (for the dual review): a secret's value in a record, a row of output or a bundle; a request to an origin that is no constant of the Program; a replay that performs a request.
        criteria:
          - "A red probe is committed first: a Program pushing a fetch fails `wb check` before the change and checks after, printing its scope"
          - "A test drives a Program from a response file to a `.done`, a `.refused` and a `.failed`, and the record replays to the same hashes on tree and C"
          - "A test shows an endpoint or secret made in `step` is refused by the checker, and a test shows what must still work (a path and a body computed at run time)"
          - "A test searches a record, the run's output and a bundle of a Program whose endpoint names a secret, and finds only the name"
          - "HOST.md, `wb help run-verbs` and the guide say what was built; both reviewers' findings are in the ledger notes"

      - title: "Slice 2: ask a model (the model constant, the request, the artifact's `sample`, canned answers headless)"
        ref: ask
        blockedBy: [fetch-headless]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: with this slice a workbench in a Claude artifact can call Claude on the viewer's account with no key, which is the shortest path to the assistant Ben described.

          What: a model constant (a tier, whether it may search, limits as data) and an ask request whose outcome carries the answer text, whether it was cut short, and the model the place applied. In an artifact the page's thin layer answers it with `sample`, passing no tool callbacks: the Program is the loop, and a model's answer is data it parses. Headless, canned answers come from `respond` and the response file. The artifact declaration gains what the set says (`sample`, and web search when a constant asks for it).

          Already decided: design doc sections 3 to 5. A model never calls a tool. An ask with search is its own scope on the card. Tokens are reported where the place gives them and absent where it does not.

          Seams: slice 1's, plus web/host.js (plumbing only, no decision), `wb_bundle::capabilities`.

          Risks: `sample`'s types were read from its how-to text, not its type definitions; read them (`describe_capabilities sample types=true`) before relying on a field. The first call asks the viewer's consent, so it must follow a click or a settled load.

          Out of scope: a provider outside an artifact (it needs slice 6's network), streaming.
        criteria:
          - "A red probe first: a Program pushing an ask does not check before the change"
          - "A test drives a two-turn loop from canned answers and the record replays on tree and C"
          - "`wb bundle` prints a declaration with `sample` for a Program that asks, and without it for one that does not"
          - "A live run in a real artifact, with Ben, is recorded with what the consent prompt showed"

      - title: "Slice 3: limits, host-held approval of writes, and an answer for an interrupted request"
        ref: approval
        blockedBy: [ask]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: an assistant that can act needs the two guards that do not depend on its author: a host that will not perform a write until the person has seen exactly what will be sent, and limits a steered loop cannot pass.

          What: `limit:` on the constants, enforced by the host, with `.refused(why: .limited)` as a new case of `Refusal`. Every write request (a fetch that is not GET or HEAD; later, a tool not declared as reading) is shown by the host with its destination and payload and performed only on a yes; a no is `.refused(why: .declined)`. Headless the answer is `respond`'s or a policy file's; with no policy and nobody to ask, a write is declined. A request found unanswered at a recovery is answered `.failed` as interrupted.

          Already decided: design doc section 4 ("Approval") and section 5 ("Budgets and limits"). Past a limit is a value, never a trap. The dialog is the host's, never drawn by a Program's view.

          Seams: slices 1 and 2's, the page's card for a missing capability (`WB009`), VIEWS.md only if the dialog needs a rule there.

          Risks: adding a case to `Refusal` breaks every Program that matches it exhaustively; count them and fix the kit's own. Approval fatigue: reads must not ask.
        criteria:
          - "A red probe first: a write is performed unasked before the change and held after"
          - "Tests show a write held, declined, approved, and allowed for the rest of a run, each replaying from its record"
          - "A test shows the request past a limit is refused as a value and the run does not trap"
          - "A test loses the worker with a request pending and finds exactly one outcome for it after recovery"

      - title: "Slice 4: tool calls (the tool constant, the request, the artifact's `mcp` and its declaration)"
        ref: tools
        blockedBy: [approval]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: reading a person's mail or calendar and acting on it is what makes an assistant more than a chat box, and in an artifact the viewer's connectors are the only outside data there is.

          What: a tool constant (a connector's name, a tool's name, whether it reads or writes; one that does not say is a write) and an invoke request whose outcome carries the result as JSON text. The artifact declaration lists each server and its tools from the set. Headless, results come from the response file. A write tool goes through slice 3's approval.

          Already decided: design doc sections 4 and 5. Tools are a closed set of build-time constants.

          Out of scope: a native MCP client for `wb run --live` or `wb job` (its own leaf, filed when a workflow outside an artifact needs a tool).

          Risks: the artifact host's types omit tool arguments, so a tool's input shape is learned from `describeTool` or a real call; a viewer outside the organization gets no `mcp` at all, which must read as `.notOffered`, not a hang.
        criteria:
          - "A red probe first: a Program pushing an invoke does not check before the change"
          - "`wb bundle` prints the `mcp` declaration computed from a Program's tool constants"
          - "A test shows a write tool held for approval and a read tool not"
          - "A live run in a real artifact with one connector, with Ben, is recorded"

      - title: "Slice 5: first dogfood of 8a (guide topic, watcher and triage tasks, the six checks, blind legs)"
        ref: dogfood-8a
        blockedBy: [tools]
        labels: [tier-sonnet]
        desc: |
          Why: only blind legs show whether an agent can build a workflow from the guide, and only program checks show the guards hold on code we did not write. This leaf is the stage's definition of done for the artifact path.

          What: `guide/topics/outside.md`; guide-trial tasks `watcher` (no model) and `triage`, with response files as given files since a leg has no network; the checks of design doc section 7 as programs (a held-out world, an injection fixture, a canary secret, replay, limits, the same run twice); legs on Sonnet, Haiku and Qwen with the usual metrics; a findings doc.

          Already decided: the checks use no model. A leg's difficulty is a finding about the design.

          Out of scope: the ladder's rung W, filed from these findings.
        criteria:
          - "Each check has a unit test that fails on a fixture built to break it"
          - "A findings doc in project/ has every leg's metrics, check results and difficulty, and says whether the hand-written state machine is the top friction"
          - "The injection fixture and the canary pass on every leg that built a working Program, or each failure is filed"

      - title: "Decision: how `wb` reaches the network for a live run (the system's curl as a child, a crate, or not at all)"
        ref: http-client
        labels: [decision]
        desc: |
          Why: Rust `wb` has no HTTP client, and the shared rules say to ask before adding a dependency. Slice 6 cannot start without the answer; slices 1 to 5 do not need it.

          The options (design doc section 8): run the system's `curl` as a child process (no dependency; the kit already runs `cc` as a child for `--engine c`); a crate with a TLS stack (a dependency and its security surface); or no live network in `wb`, leaving live calls to the page and the C export (then the watcher cannot run unattended from `wb`).

          Recommendation: `curl` as a child.
        criteria:
          - "Ben's choice is recorded in the design doc"

      - title: "Slice 6: live fetch and secrets (the page's fetch, `wb run --live`, the environment, the echo search, the scoped card)"
        ref: live-net
        blockedBy: [dogfood-8a, http-client]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: the watcher and the currency converter need the real network, and this is where a real secret first exists, so it is where the secret rules are proved and not only stated.

          What, from the outside: a plain page and `wb run --live host.net` perform a fetch for real, to granted origins only, with a secret resolved from where the place keeps it and attached to its endpoint's origin alone. No cookies are sent, a redirect to another origin is not followed, and a response that holds the secret's value is failed and not logged. The page's card lists and grants scopes one by one.

          Detail this leaf from slice 5's findings before building it.
        criteria:
          - "The canary check passes against a loopback echo server: zero hits in the record, the store, the bundle and every output row"
          - "A test shows a cross-origin redirect is not followed and a request to an ungranted origin is refused"

      - title: "Slice 7: wake and `wb job` (a timer request, durable wakes, unattended bounded runs)"
        ref: wake-job
        blockedBy: [live-net]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: a watcher that runs only while someone looks at it is not an automation. The design's answer keeps the Program model whole: many short recorded runs chained by `persist`, not one endless run.

          What, from the outside: a `Wake` request answered at its time on a `.demand` clock; `wb job <file>` runs a Program live until nothing is due, writes the run's record, prints the next wake and exits, under a policy file; a wake that outlives its run is kept by the place and answered in the run that is live when it comes due.

          Detail this leaf from slice 5's findings before building it.
        criteria:
          - "Two `wb job` runs carry a wake across, and each run's record replays alone"
          - "A run with nothing due exits without calling out"

      - title: "Slice 8: streaming partials for an ask (opt-in, logged, merged while they wait)"
        ref: stream
        blockedBy: [ask]
        desc: |
          Why: a long answer with nothing on screen reads as a hang.

          What, from the outside: an ask with `stream: true` also feeds an input of partials, each carrying the text added since the last; partials that wait for a slow Program are merged without loss and their rate is capped; the final outcome is unchanged; a replay shows the same partials.

          It shares "a port's `max` is the credit" with stage 7's streams. Detail it after slice 5, and check then whether stage 7 has defined that rule.
        criteria:
          - "A recorded streamed ask replays to the same hashes, and a test shows waiting partials merged with no text lost"

      - title: "Design 8c: a little server in Bench (a Program that answers requests)"
        ref: server-design
        blockedBy: [fetch-headless]
        labels: [tier-opus]
        desc: |
          Why: Ben (2026-12-21): "I want the ability to create a little server in Bench as well at some point." Wanted, not scheduled: the design waits for slice 1, whose request, status, header and body types it reuses.

          What: a dated design doc for Ben's ruling, before any build. The starting idea: a request arrives as a logged input, the Program pushes a response on an output naming that request, and a replay reads the log and opens no socket.

          Questions to answer: where it runs (the `wb` command line and a C export; a page or an artifact cannot listen); what one step per request costs, and what happens to requests that wait; how a response that needs a call out of its own is held open; what a Program that never answers does to the client (a time limit the host enforces); a long-lived process and its growing record, which the design's row 5 avoided by bounded runs; static files and the workbench's own page; the default bind address (loopback unless the person says otherwise) and the capability scope it shows; limits on body size and count; which HTTP code does the parsing (the kit has none: ask before a dependency).

          Also examine: one server Program orders everyone's requests into one log, which may be the conflict story Ben requires before stage 8b's shared state. Say whether it is.

          It must serve a webhook receiver and a small read-only data service, not only a server for a workbench's page.
        criteria:
          - "A dated design doc in project/ gives options, a recommendation, slices with red probes, and a table of questions for Ben"
          - "It says what must never happen (listening beyond loopback unasked, a request that can crash the server) and how each is tested"
```
