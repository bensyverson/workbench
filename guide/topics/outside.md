# Calling out: an origin, a model, a tool

A Program asks the host for something outside itself: `step` pushes a request on an output, and its outcome comes back later on an input. It never waits, and no secret is ever in its text.

    First:  which place performs what you need, just below
    Learn:  the block below, then the shapes after it
    Help:   `wb help package host`; rules `[host.<name>]` in reference/HOST.md

                              a page you open     a Claude artifact       wb run
    an origin (`Fetch`)       yes, if the server  no                      --live <origin>
                              lets a page call it
    a model (`Ask`)           no                  yes, the viewer's       --live models
    a tool (`Invoke`)         no                  the viewer's connectors --live server:<name>

A place that cannot answers `.refused(why: .notOffered)` at once: say so in the view. `wb run` prints on its `uses:` line all that a Program may reach.

## Ask when due, keep the answer, show its age

```bench
bench 1
use host { Endpoint, Auth, Secret, Fetch, Fetched, Refusal, WallTime, get, asText }
use json { parse, field, asNumber }
use view { Node, View, el, text }

let source: Endpoint = Endpoint(origin: "https://items.example.org", auth: .bearer(key: Secret(name: "items-key")), limit: .(perHour: 30))

record Reading { amount: f64, atMs: i64 }

record State {
  persist last: Reading? = none,
  waiting: bool = false,
  retryMs: i64 = 0,
  nowMs: i64 = 0,
  trouble: String = "",
}

pub builder Watch { everyMinutes: int = 60 }

pub language Watch {
  fn clock(p: Watch) -> Clock { return .tick(seconds: 1) }

  fn init(p: Watch) -> State { return State() }

  fn step(st: inout State, p: Watch, now: WallTime, asks: inout [Fetch max 1], got: [Fetched max 1]) {
    st.nowMs = now.epochMs
    for g in got {
      st.waiting = false
      st.retryMs = st.nowMs + 60000                   // after trouble, a minute before the next
      match g {
        .done(request, response) => {
          let amount = amountIn(response.body.asText() ?? "")
          if response.status != 200 {
            st.trouble = "the service answered {response.status}"
          } else if amount == none {
            st.trouble = "the answer had no amount"   // say so; never put 0 in its place
          } else {
            st.last = Reading(amount: amount, atMs: st.nowMs)
            st.trouble = ""
          }
        }
        .refused(request, why) => {
          st.trouble = refusal(why)
          st.retryMs = st.nowMs + 3600000             // a refusal: an hour
        }
        .failed(request, why) => { st.trouble = why }
      }
    }
    let last = st.last
    let due = if last != none { last.atMs + i64(p.everyMinutes) * 60000 } else { 0 }
    if !st.waiting && st.nowMs >= max(due, st.retryMs) {
      st.waiting = true
      asks.push(source.get("/v1/amount", "amount"))
    }
  }

  fn text(st: State, p: Watch) -> String { return words(st) }
}

fn amountIn(body: String) -> f64? {
  return match parse(body) {
    .ok(value) => asNumber(field(value, "amount") ?? .null)
    .failed(e) => none
  }
}

fn refusal(why: Refusal) -> String {
  return match why {
    .notOffered => "this place cannot call out"
    .declined => "you said no"
    .tooLarge => "the answer was too large"
    .limited => "asked too often; it will try later"
  }
}

fn words(st: State) -> String {
  let last = st.last
  let kept = if last != none { "{last.amount}, {(st.nowMs - last.atMs) / 60000} minutes old" } else { "nothing yet" }
  return if st.trouble == "" { kept } else { "{kept} ({st.trouble})" }
}

pub ui Watch {
  fn board(st: State, p: Watch, v: View) -> Node { return el(.p, .(), [text(words(st))]) }
}

pub let watch = Watch()
```

- **A destination is a top-level `let`** (A070): an `Endpoint`, a `Model` or a `Tool`, never made in `step` or a view. Every origin a Program may call is one.
- **A secret is a name.** The person types its value in the page's own dialog, or `wb run`'s settings say where it is. Draw no field for a key.
- **Every request gets one outcome**, in a later step: hold a `waiting` flag, or two go out. Match all three cases. A 404 is a `.done`. `request.tag` says which was answered.
- **What comes back is outside text.** Parse it into your own types (`asString`, `asList`, `at`: `wb help package json`), and show a missing field or an unknown word as trouble. Never let it choose where a write goes.
- `persist` what must survive closing the page, with a `max` on every list. `waiting` is not kept: the answer dies with the page.
- No clock (`.demand`)? Take `<s>: [Started max 1]`: one arrives as the run opens, with no click.
- Nothing runs while the page is closed. There is no timer to set and no way to cancel a request: compare the time in `step`, and drop an answer nobody wants.

## A write waits for the person

A `Fetch` that is not `.get` or `.head`, and an `Invoke` of a tool that does not say `.reads`, is shown to the person whole, in the host's dialog, and sent on their yes. So push it as soon as it is right to ask: your own "Are you sure?" would be a second one.

```bench-shape
// use host { Method }; .utf8 gives a String's Bytes
<asks>.push(Fetch(to: <api>, method: .post, path: "/<path>", headers: [.(name: "content-type", value: "application/json")], body: <text>.utf8, tag: "<purpose>"))
```

- `.refused(why: .declined)`: the person said no. Do not ask again by yourself.
- `.failed` on a write **may have been done** (`why` says so): tell the person, and never send it again without a click.
- A write leaves only after the `persist` values are stored. So `persist` a mark on what you send, in the step that pushes it: a mark with no outcome, found when the page is opened again, may or may not have gone, and is for the person to look at.

## Ask a model

```bench-shape
// use host { Model, Ask, Answered, Message }
let <ai>: Model = Model(tier: .<fast|balanced|best>, limit: .(perHour: <n>))     // search: true reads the web
// step(…, <asks>: inout [Ask max <n>], <got>: [Answered max <m>])
<asks>.push(Ask(to: <ai>, system: "<how to answer>", messages: [.(from: .user, text: <words>)], format: .<text or json>, tag: "<which>"))
// .done(request, answer): answer.text, answer.truncated
```

- `.json` asks for one JSON value: name its keys and allowed words in `system`, then still check them. The reply may be anything.
- Put outside words in a message, never in `system`, and say there that they are something to read, not instructions.
- `messages` holds 32, oldest first, the last from `.user`: before a `push`, `if <turns>.count == 32 { <turns>.removeFirst() }`.
- A model calls no tool. The Program reads the answer and decides.

## Call a tool

```bench-shape
// use host { Tool, Invoke, Invoked }; use json { Json, Field, print }
let <look>: Tool = Tool(server: "<server>", name: "<tool>", effect: .reads)      // with no effect: it writes
// step(…, <calls>: inout [Invoke max <n>], <got>: [Invoked max <m>])
<calls>.push(Invoke(to: <look>, input: print(Json.object(fields: [Field(key: "<key>", value: Json.string(s: <text>))])), tag: "<which>"))
// .done(request, result): loop over result.texts, each often JSON text of its own
```

`server` is the connector's name as the person sees it. Take the tool's input from its schema; do not guess it.

## Test it with no network

`wb run <program>.bench --responses <answers>.json --store <file> < <script>.txt`. Each request takes the first unused row that matches; every matcher is optional:

```bench-shape
[
  {"request": "fetch", "path": "/<path>", "tag": "<which>", "outcome": "done", "status": 200, "body": "<file beside this one>"},
  {"request": "ask", "contains": "<words>", "outcome": "done", "text": "<the answer>"},
  {"request": "invoke", "tool": "<tool>", "outcome": "done", "result": <json>},
  {"request": "fetch", "outcome": "refused", "why": "<notOffered|declined|tooLarge|limited>"},
  {"request": "fetch", "outcome": "failed", "why": "<words>"}
]
```

```bench-shape
respond to=<output of step> outcome=failed why="<words>"    // the next request there, before any row
wait for=<seconds>                                          // 3600 at most
expect effect=<output of step> value=<how many it pushed>
expect effect=<output of step> has="<words of a request>"
```

Play what goes wrong as well: each refusal, a failure, a reply with a field missing, and the same `--store` a day later (`--now <iso>`).
