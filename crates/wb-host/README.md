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
| `Capability`, `Kind`, `Place`, `ArtifactNeed` | the seven capabilities (`host.file.pick`, `host.date`, `host.store`, `host.file.save`, `host.image`, `host.net.call`, `host.model`), the four kinds of `[host.kinds]`, the three places (page, artifact, headless), and what an artifact host must be told |
| `DEFS: [Def; 6]` | **the table, one row a capability, which each capability leaf fills**: `kind`, `offered` (its row of the place matrix), `artifact` (the artifact capabilities it needs), `without` (what the Program gets when run anyway), `headless_default`, and `find` (its finder over the checked tree). A leaf replaces its row's `find` (now `never` for `host.file.save`; `host.date`'s, `host.file.pick`'s (a `step` input of the `host` package's `File`) and `host.store`'s (a `persist` field of the record `init` returns) are real) and sets the rest |
| `language_of(&checked, decl)`, `let_named(&checked, name)` | the `language` block of the Program a `let` holds, and the top-level `let` called `name` (a workbench's part): how `wb check` finds a part's hooks |
| `uses_of_language`, `uses_of_program`, `uses_of_parts`, `uses_of_entry`, and each `_with(defs, ...)` | the set of a `language` block, of the Program a `let` holds, of the `let`s named (a workbench's parts), of every Program the entry file holds (what `wb bundle` declares for). The `_with` forms take another table, which is how tests give the core a capability the real table lacks |
| `CapabilitySet` | a set: `insert`, `extend` (union), `uses_line()` (`uses: host.date, host.file.save` or `uses: none`), `uses_line_with(&origins)` (`host.net.call <origin>`, once for each), `uses_line_scoped(&scope_texts(destinations))` (the same for models too), `artifact_needs(defs)` |
| `Offers::new(place)`, `deny`, `grant` (a performer the session has), `decide(&set) -> Decision` | what a place offers, less what was denied; the up-front decision. A **call** it lacks is in `Decision::refused` with `refusal` text naming each and where it is offered (the run's N026). An **input or effect** it lacks is in `anyway`, with `anyway_notes` (the page's Run anyway card). Today every capability is an input or an effect, and every place offers all but `host.net.call` and `host.model`, which only headless does (simulated): so a `Fetch`, `deny` or a test's table makes a decision non-empty |
| `Settings`, `DEFAULT_NOW_EPOCH_MS`, `UnknownCapability` | the headless place's simulator settings: the clock at the start (`2026-01-01T12:00:00Z`, offset 0; `set_now(text)` for `--now`), and `deny(name)` for `--deny`. A capability leaf adds the settings its simulator needs (the store file, the out folder) |
| `Picture`, `PictureFormat`, `PictureError`, `PictureCodecs`, `fitted(w, h, fit)`, `header_size(bytes)`, `MOST_PIXELS` | the picture call (`[host.decode]`): the trait a place with codecs of its own gives the session (`wb run`'s are `crates/wb-cli/src/pictures.rs`), and the size limit and `fit` rule every place keeps (`web/pictures.js` holds the same two); `header_size` is a PNG's or JPEG's size without decoding it, by which the core refuses a picture too large before the page sees it |
| `Scope`, `scopes(destinations)`, `secret_name_problem`, `holds_destination` (a list covers a destination it holds, equal by what it says, under a limit no tighter), `origin_problem`, `endpoint_problem`, `request_problem(request, destinations, body_len)`, `writes`, `auth_header`, `response_headers` | what a `Fetch` must be before a place may perform it, and which response headers it keeps (`[host.endpoint]`, `[host.fetch-request]`, `[host.response-headers]`): pure, over the request as the log writes it. No message repeats a value of the request |
| `sample::{call, read, Reply, Stopped}` | what the artifact's `sample` is given for an `Ask` (turns, tier word, cache, what `limits()` must offer) and how what it said is read (`[host.ask]`); the page's JavaScript only carries the two |
| `mcp::{input, hint, result, tool_failed}` | MCP itself, whichever client calls: the object an `Invoke` sends, what `readOnlyHint` says, and a tool result as its texts, `left`, its own error or too large |
| `mcp_artifact::{refused, call, listing, read}` | the Claude artifact's adapter: what is refused unasked (the page's own store), the call `web/tools.js` is given, what a listing proves, and the outcome of each of the artifact's error codes |
| `Limit` (`of(destination)`, `no_looser_than`, its words and `--json`), `without_limit`, `model_problem` | a destination's `limit` (`[host.limit]`): left out of what is counted, tallied and compared, save that the run's list takes no looser one |
| `ask::{problem, Stop, MOST_TEXT}`, `ask::{json_reply, reply_text}`, `ask::{Answer, Source, Tier}`, `ask::{model_scopes, ModelScope, is_model}`, `scope_texts(destinations)` | whether an `Ask` may go and what it gets when not, what a reply reads as under `format: .json` (always a slice of it), the `Answer` record as the log writes it, and a model or origin as a card names it (`[host.model]`, `[host.ask]`): pure, so every place that asks a model judges alike |
| `parse_instant(text) -> Result<WallInstant, String>`, `WallInstant { epoch_ms, offset_minutes }`, `WallInstant::text()` | the text of `now at=` and `--now`: `yyyy-mm-ddThh:mm:ss` and `Z`, `+hh:mm` or `-hh:mm`, whole seconds, no looser (the error names the shape). `text()` writes one back in its own zone. The calendar math is Hinnant's civil-days algorithm, in Rust: the Bench `date` package's is its own |

## Who calls it

- `wb check` (wb-commands): `uses_of_parts` for each workbench's parts, printed as `uses: …` and in `--json` as `uses: {<workbench>: [...]}`.
- `wb bundle` (wb-commands): `uses_of_entry`, then `wb_bundle::capabilities` (the one function from a set to the artifact declaration: the page's own `downloads` and `sample`, plus each capability's `artifact` needs, so `host.store` adds `db` and `user`) and `wb_bundle::declaration`.
- The run (wb-run): `RunOptions::offers`, a start's N026 when a call is missing. `None` offers everything.
- The page and headless page (wb-core `session_run/host_gate.rs`): before a new run starts the gate decides for the file. Refused: N026 in the report. Held: the Timeline pane lists what is missing with *Run anyway* (`WB009`); headless it never holds (nobody to ask), it notes and runs without. The page's host reports its place and `?deny=` through the `live_host` export; a name that is no capability refuses every run with a finding listing the known names (`parse_denied`, as `--deny` does). A new text is judged whether the run takes it in place or anew: a text that newly uses what the place lacks is held like one that does not check (the run keeps its last text, the card is for the new one); a text with errors drops the hold.
- `wb run --deny <capability>` and `--now <instant>` (wb-cli): `Settings::deny`, `Settings::set_now`; wb-core's headless host hands the settings' clock to the session (`SessionRun::with_wall`) and the `now` verb moves it (`parse_instant`).

## Traps

- **A capability leaf's finder never finds anything** → its row's `find` is `never` until the leaf replaces it; the finder reads the checked tree (`LanguageInfo`, `ck.uis`), never text.
- **`wb check` says `uses: none` for a part whose capability is used in another module** → the finder reads the part's own `language` block; a part is found by its `let`'s name in the checked files (`uses_of_parts`).
