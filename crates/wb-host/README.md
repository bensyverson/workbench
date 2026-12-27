# wb-host: the host core

What a Bench Program uses of the place it runs in, found by use and never declared ([bench/HOST.md](../../bench/HOST.md) `[host.by-use]`), what each place offers, the decision made before a run starts (`[host.refuse-up-front]`) and the headless simulator's settings (`[host.headless]`). A library; `wb`, the run and the page are thin consumers. It reads a checked tree (`bench-check`) and does no I/O.

```text
let set = wb_host::uses_of_parts(&checked, ["a", "b"]);    // a workbench's: the union of its parts'
set.uses_line()                                             // "uses: host.date" (what `wb check` prints)
let d = wb_host::Offers::new(Place::Artifact).decide(&set);  // d.refused: calls the place lacks; d.anyway: inputs and effects
```

## API

| Item | Does |
|---|---|
| `Capability`, `Kind`, `Place`, `ArtifactNeed` | the eight capabilities (`host.file.pick`, `host.date`, `host.store`, `host.file.save`, `host.image`, `host.net.call`, `host.model`, `host.tool`), the four kinds of `[host.kinds]`, the three places (page, artifact, headless), and what an artifact host must be told |
| `DEFS: [Def; 6]` | **the table, one row a capability, which each capability leaf fills**: `kind`, `offered` (its row of the place matrix), `live` (whether `wb run --live` performs it), `artifact` (the artifact capabilities it needs), `without` (what the Program gets when run anyway), `headless_default`, and `find` (its finder over the checked tree). A leaf replaces its row's `find` (now `never` for `host.file.save`; `host.date`'s, `host.file.pick`'s (a `step` input of the `host` package's `File`) and `host.store`'s (a `persist` field of the record `init` returns) are real) and sets the rest |
| `language_of(&checked, decl)`, `let_named(&checked, name)` | the `language` block of the Program a `let` holds, and the top-level `let` called `name` (a workbench's part): how `wb check` finds a part's hooks |
| `uses_of_language`, `uses_of_program`, `uses_of_parts`, `uses_of_entry`, and each `_with(defs, ...)` | the set of a `language` block, of the Program a `let` holds, of the `let`s named (a workbench's parts), of every Program the entry file holds (what `wb bundle` declares for). The `_with` forms take another table, which is how tests give the core a capability the real table lacks |
| `CapabilitySet` | a set: `insert`, `extend` (union), `uses_line()` (`uses: host.date, host.file.save` or `uses: none`), `uses_line_with(&origins)` (`host.net.call <origin>`, once for each), `uses_line_scoped(&scope_texts(destinations))` (the same for models too), `artifact_needs(defs)` |
| `Offers::new(place)`, `deny`, `grant` (a performer the session has), `decide(&set) -> Decision` | what a place offers, less what was denied; the up-front decision. A **call** it lacks is in `Decision::refused` with `refusal` text naming each and where it is offered (the run's N026). An **input or effect** it lacks is in `anyway`, with `anyway_notes` (the page's Run anyway card). Today every capability is an input or an effect. Every place offers all but `host.net.call` (the plain page and headless), `host.model` and `host.tool` (headless and the artifact) |
| `places(set, destinations) -> Places` | what each place cannot perform (`[host.by-use]`): the lines `wb check` (all) and `wb bundle` (`page_lines`) print, from each row's `offered` and `live` and the `Model`s |
| `Settings`, `DEFAULT_NOW_EPOCH_MS`, `UnknownCapability` | the headless place's simulator settings: the clock at the start (`2026-01-01T12:00:00Z`, offset 0; `set_now(text)` for `--now`), and `deny(name)` for `--deny`. A capability leaf adds the settings its simulator needs (the store file, the out folder) |
| `Picture`, `PictureFormat`, `PictureError`, `PictureCodecs`, `fitted(w, h, fit)`, `header_size(bytes)`, `MOST_PIXELS` | the picture call (`[host.decode]`): the trait a place with codecs of its own gives the session (`wb run`'s are `crates/wb-cli/src/pictures.rs`), and the size limit and `fit` rule every place keeps (`web/pictures.js` holds the same two); `header_size` is a PNG's or JPEG's size without decoding it, by which the core refuses a picture too large before the page sees it |
| `Scope`, `scopes(destinations)`, `secret_name_problem`, `holds_destination` (a list covers a destination it holds, equal by what it says, under a limit no tighter), `origin_problem`, `endpoint_problem`, `request_problem(request, destinations, body_len)`, `writes`, `auth_header`, `response_headers` | what a `Fetch` must be before a place may perform it, and which response headers it keeps (`[host.endpoint]`, `[host.fetch-request]`, `[host.response-headers]`): pure, over the request as the log writes it. No message repeats a value of the request (a header's name is given where its value is refused) |
| `live::{Transport, Request, Response, Failure, Method}`, `live::{request_of, perform, Reply}` | a live call (`[host.live]`): the transport's trait, which knows nothing of a `Fetch`; the URL and headers of a judged one; what comes of the reply, the echo search and the refusal of an encoded one included (shared with `model`). A `Request` carries its own time limit (`FETCH_TIME` for a fetch). [wb-live](../wb-live/README.md) is the `curl` transport |
| `page_fetch::{key_of, call, came, Came}` | a plain page's fetch (`[host.page-fetch]`): the key a judged `Fetch` needs, the call the page sends as JSON (`live`'s URL and headers, no secret's value), and what the page's answer comes to, in the kit's words (`Unsent`, `Unrecorded` and `NoKey`: nothing left the page). A key's length is `wb_abi::schema::key_value`, the page's too |
| `secrets::{read_settings, PersonSettings, Binding, bind, bind_models, bind_server, Secrets, row_variable}` | the person's settings, one reader of `secrets`, `models` and `servers`, and the rule that binds a secret's value to one origin (`[host.secret]`), an endpoint's or a row's; `bind_server` also gives a child's variables, each held to be searched for and sent nowhere (`search_for`); `extend` joins two, so that a run searches for every value it holds; `Secrets` shows no value in `Debug` |
| `model::{Row, Api, Models}`, `ask::is_model_name` | a row of the settings' `models`, checked: the key, the format, the base and its origin, the provider's name, the secret's name. `is_model_name` is 1 to 200 visible ASCII characters, for a row's key and a Program's `prefer` alike |
| `model::{request_of, perform, Outcome, Absent, ASK_TIME, MOST_REPLY}` | an `Ask` to one row: the request in the row's format, and what its response comes to. `Outcome::Absent` says the row's model is known not to have answered (nothing sent, or 404), so that a fallback reads no words. The row is the caller's choice; a format is one file behind the `Format` trait (`model/chat.rs`, `model/messages.rs`), the turns both send `model/turns.rs` |
| `asker::{ModelAsker, model_asker, Reply}` | who answers asks in a place (`None`: nobody), and all the core needs of it: what is refused unsent, the call as text, what its reply comes to. The artifact's `sample` (`sample.rs`, private) is the first; it gives the turns, tier word, cache and what `limits()` must offer, and refuses a `fallback: .refuse` (`[host.ask]`). The page's JavaScript only carries the two texts |
| `Stopped` | why a place refuses a request, shared by the askers and tool callers |
| `mcp::{hint, result, tool_failed}` | MCP itself, whichever client calls: what `readOnlyHint` says, and a tool result as its texts, `left`, its own error or too large |
| `mcp::{ServerRow, Servers}` | the rows of the settings' `servers`: a command and its variables' names, or a URL and its secret's (`[host.live-tools]`) |
| `mcp::{Server, Limits, OpenError}` | a local or remote MCP server, its tools listed; `Server` is `caller::ToolServer` under its MCP name. `OpenError::Binds` (the settings; exit 4) or `Server` (exit 5) |
| `mcp::Remote::open(RemoteRow, transport, secrets, limits, elapsed)` | a server over HTTP, both kinds; `elapsed` is the time since the call, so that the start has one time. Dropping it ends a legacy session |
| `mcp::{Opening, Opened, Call, Talk, Came, Step, Echoes}` | the conversation over lines, told what came in and saying what to write; [wb-live](../wb-live/README.md)'s `Local` carries it |
| `caller::{ToolCaller, tool_caller, Listing, Reply, refuses}` | who calls tools in a place (`None`: nobody), and all the core needs of it: what is refused unasked, what a listing says of the tool, the call as text, what its reply comes to. The Claude artifact's `mcp` (`mcp_artifact.rs`, private) is the one there is. `refuses` asks it of a tool by name, for `wb bundle`'s declaration |
| `caller::ToolServer` | a server a live run calls and holds: `listing(tool)` (`None`: not listed), `names()`, `call(invoke, effect) -> caller::Reply`. What `wb-core`'s live host is given |
| `line`, `visible`, `json_escaped` | a text a person is shown, with what would not be seen written out; the last keeps a JSON text's value |
| `Limit` (`of(destination)`, `no_looser_than`, its words and `--json`), `without_limit`, `model_problem` (`prefer`, `fallback` and the limit) | a destination's `limit` (`[host.limit]`): left out of what is counted, tallied and compared, save that the run's list takes no looser one |
| `ask::{problem, Stop, MOST_TEXT}`, `ask::{json_reply, reply_text}`, `ask::{Answer, Source, Tier, AnsweredBy}`, `ask::{Fallback, preferred}`, `ask::{model_scopes, ModelScope}`, `scope_texts(destinations)` | whether an `Ask` may go and what it gets when not, what a reply reads as under `format: .json` (always a slice of it), the `Answer` record as the log writes it, and a model or origin as a card names it (`[host.model]`, `[host.ask]`): pure, so every place that asks a model judges alike |
| `Destination::of(record)` (`Endpoint`, `Model`, `Tool`) | the kind of a request's `to` or of a built constant, the one place that tells them apart (`[host.destination]`) |
| `tool::{tool_problem, problem, input, MOST_INPUT}`, `tool::{ToolEffect, ToolResult, MOST_TEXTS}`, `tool::{tool_scopes, ToolScope}` | what a `Tool` constant may be, whether an `Invoke` may go, the one JSON object it sends (a place sends and shows what `input` returns, written again), what a tool's answer is to a Program, and a tool as a card names it (`[host.tool]`, `[host.invoke]`) |
| `parse_instant(text) -> Result<WallInstant, String>`, `WallInstant { epoch_ms, offset_minutes }`, `WallInstant::text()` | the text of `now at=` and `--now`: `yyyy-mm-ddThh:mm:ss` and `Z`, `+hh:mm` or `-hh:mm`, whole seconds, no looser (the error names the shape). `text()` writes one back in its own zone. The calendar math is Hinnant's civil-days algorithm, in Rust: the Bench `date` package's is its own |

## MCP (`src/mcp/`)

Settled in [the slice's design](../../project/2026-12-22-mcp-client-slice-design.md). Invariants:

- No I/O, thread or clock: time passed is told (`Came::ProbeOver`, `Came::Late`, `elapsed`).
- A call's `arguments` are `tool::input`'s value. No id is used twice, and only a reply with the call's own id answers it.
- A secret is searched for in the bytes and in every decoded text of a reply, errors included.
- JSON from outside, a model provider's too, is read by `outside.rs`: an unpaired surrogate escape is U+FFFD. A line that starts as a message and does not read ends what is out.
- A dropped legacy session is opened again before the next call, and no call is sent twice.
- A server's words are repeated only as `tool_failed`; its tool names only where a `Tool` may hold them.
- A listing has at most 100 pages and 4 MiB; `x-mcp-header` is read over HTTP alone.

## Who calls it

- `wb check` (wb-commands): `uses_of_parts` for each workbench's parts, printed as `uses: …` and in `--json` as `uses: {<workbench>: [...]}`.
- `wb bundle` (wb-commands): `uses_of_entry`, then `wb_bundle::capabilities` (the one function from a set to the artifact declaration: the page's own `downloads` and `sample`, plus each capability's `artifact` needs, so `host.store` adds `db` and `user`) and `wb_bundle::declaration`.
- The run (wb-run): `RunOptions::offers`, a start's N026 when a call is missing. `None` offers everything.
- The page and headless page (wb-core `session_run/host_gate.rs`): before a new run starts the gate decides for the file. Refused: N026 in the report. Held: the Timeline pane lists what is missing with *Run anyway* (`WB009`); headless it never holds (nobody to ask), it notes and runs without. The page's host reports its place and `?deny=` through the `live_host` export; a name that is no capability refuses every run with a finding listing the known names (`parse_denied`, as `--deny` does). A new text is judged whether the run takes it in place or anew: a text that newly uses what the place lacks is held like one that does not check (the run keeps its last text, the card is for the new one); a text with errors drops the hold.
- `wb run --deny <capability>` and `--now <instant>` (wb-cli): `Settings::deny`, `Settings::set_now`; wb-core's headless host hands the settings' clock to the session (`SessionRun::with_wall`) and the `now` verb moves it (`parse_instant`).

## Traps

- **A refusal of a model's row or secret must not be `Outcome::Absent`** → `Absent` lets another model be asked, so it is for nothing sent by the transport and for 404 alone.
- **A capability leaf's finder never finds anything** → its row's `find` is `never` until the leaf replaces it; the finder reads the checked tree (`LanguageInfo`, `ck.uis`), never text.
- **`wb check` says `uses: none` for a part whose capability is used in another module** → the finder reads the part's own `language` block; a part is found by its `let`'s name in the checked files (`uses_of_parts`).
