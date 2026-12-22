# Tool calls: slice 4 of stage 8a, settled (2026-12-22)

Leaf `R58u7u`. It applies [the stage 8 design](2026-12-18-network-and-agent-workflows-design.md) (sections 4 and 5) and [the paper dogfood's changes](2026-12-21-stage-8a-paper-dogfood-findings.md) to what the artifact's `mcp` really offers, read from its type definitions (`describe_capabilities mcp types=true`, runtime contract 0.2.111, 2026-12-22), and to the code at `27658bb7`. Decided by the main thread, session 116; the last section says when Ben would pick otherwise. Readers it must serve: a triage assistant (reads mail, sends one), a tracker that files an issue from a survey's answer (no mail, no model), a dashboard that only reads, and later a command line with its own MCP client, which has no viewer and no shell to prompt.

> **Changed 2026-12-22, after Ben: "this is all too tied to Claude.ai at the moment".** The types, the rules every place follows and the headless half describe any MCP host. What is only true of a Claude artifact (its error codes, `kind: "artifact"`, the refusal of `artifacts_data`, the declaration) belongs to its adapter, one of several. So rule 2 no longer refuses `artifacts_data` in the constant: the adapter does, before anything is shown. `server` is the name the place knows the server by. The wiring reaches the adapter through a seam that names no provider (leaf `r6A3zO`), and live requests outside Claude (`NOtoh0`, `r6A3zO`) now come before slice 5's legs. A client for `wb` is leaf `MoXT4z`.

## The types, in `host`

```
export enum Effect { reads, writes }
export record Tool { server: String, name: String, effect: Effect = .writes, limit: Limit = Limit() }   // build time only (A070)
export record Invoke { to: Tool, input: String = "{}", tag: String = "" }
export record ToolResult { texts: [String max 64], left: int = 0 }
export union Invoked { done(request: Invoke, result: ToolResult), refused(request: Invoke, why: Refusal), failed(request: Invoke, why: String) }
```

- `server` is the connector's display name, `name` the tool's.
- `texts` is what the tool answered: its structured content as one JSON text where it gives any, else each of its text blocks, in order. A tool may answer one block for each item, so a Program loops over `texts`. `left` counts what is not there: pictures, other blocks, and texts past 64. All of it is outside text.
- The draft's `result: String` is dropped: the first block alone passes for the whole answer, and nothing would say otherwise.

## Rules

1. **A `Tool` is a destination**, as an `Endpoint` and a `Model` are: made at build time, on the run's list, held on the card when an edit adds one, changes its `effect` or loosens its limit (WB009). `wb check` prints `host.tool <server>/<name>`, then ` that writes` or ` that reads`, then the limit; `--json` has `{server, tool, effect, limit?}`.
2. **What no Program may hold** (N022, and `wb check`): a `server` that is empty, over 100 characters, or has a control character or a space at an end; a `name` that is not 1 to 128 letters, digits, `_`, `.` or `-`; a limit below 1; and the server `artifacts_data`, which is the page's own store and asks nobody.
3. **`input` is one JSON object.** What is sent, and what the dialog shows, is the value the core parsed, written again by the core. Text that is no object, that has a key twice, or a number that does not come back the same (a long id written as a number) is `.failed` with words. More than 256 KiB is `.refused(why: .tooLarge)`.
4. **A tool that writes goes the way of a write**: slice 3's hold, the store first, "already sent" after an edit, `.declined` or `interrupted` after a lost worker.
5. **`.reads` is the Program's word, and the connector must agree.** A read goes unasked only where the connector itself says the tool only reads (`readOnlyHint: true`). Where it says otherwise, or nothing, the call is held for the person like a write, and the dialog says so: *The Program says this tool only reads. The tool’s server does not say so.* Without this, one wrong word in a constant sends mail with nobody asked. The hint is the connector's own claim, so HOST.md says what it is worth.
6. **The connector is looked up before anything is shown.** The core asks the page for the server's listing (`listTools(server)`), and the call waits. No `mcp` at all, or a server the listing says is Claude's own (`kind: "artifact"`), is `.refused(why: .notOffered)`, with no dialog. A server that is not listed, or has no tools listed, goes on: the shell asks the viewer to connect or to choose at the first call. A listing that proves a read is kept until the run ends; one that does not is asked for again, since the hints come only after the viewer has allowed the connector.
7. **The order:** answered for a lost worker, denied, held back (headless), malformed or not on the list, not offered, the listing, the store (for a call that will be held), the limit, the person, handed over.
8. **The core decides and the page's JavaScript carries**, as with an ask. JavaScript calls `callTool(server, tool, input, {cache: false})` and hands back what came. No time limit of the kit's own, and no retry.
9. **A write whose effect is not known is never `.refused`.** See the next table.
10. **A tool may be called from a workbench file.** A fetch there is refused because nothing recovers its run; here every write is put to the person, and the tally of writes outlives the worker, so a repeat is shown as already sent.
11. **A plain page offers no tools**: `.notOffered`.
12. **No tool is offered to a model**, as slice 2 has it.

| What `mcp` says | Outcome |
|---|---|
| `use("mcp")` is `null` or late (10 s); `not_granted`, `capability_disabled`, `capability_removed`, `held_export`, `blocked_by_policy`, `self_only`, `user_changed` | `.refused(why: .notOffered)` |
| `not_in_manifest`, `consent_required`, `approval_required`, `cancelled` (the kit passes no signal, so it is the viewer's no) | `.refused(why: .declined)` |
| `rate_limited` | `.refused(why: .limited)` |
| `needs_reauth`, `server_not_connected`, `selection_required`, `server_not_found` | `.failed`, in words a person can act on, naming the connector |
| `bad_request`, `transform_error` | `.failed` with the code |
| `tool_error` | `.failed(why: "the tool failed: <its message>")`, at most 2,000 characters |
| `response_too_large`, or over 1 MiB of text | a read: `.refused(why: .tooLarge)`; a write: `.failed`, saying that it may have been done |
| `server_unavailable`, `upstream_error`, an unknown code, a reply that does not read | `.failed` with the code; for a write, saying that it may have been done |

`not_in_manifest` is also what a page gets whose declaration lacks the tool. The two cannot be told apart, and HOST.md says so.

## The declaration

`wb bundle` adds `"mcp": {"servers": [{"server": "<server>", "tools": ["<tool>", …]}]}`, each server and tool once, sorted, from the `Tool` constants of every bundled Program that calls one. Nothing is added for a page with none.

## Headless

- `respond to=<port> outcome=done text="<answer>"` gives one text.
- A row: `{"request": "invoke", "server": "<server>", "tool": "<name>", "contains": "<words>", "tag": "<purpose>", "outcome": "done", "result": <JSON>}`. `server`, `tool`, `contains` (in the input) and `tag` match, each optional. A `done` row needs one of `result` (a JSON value; a string is taken as it is), `results` (an array of them, a text each) or `body` (a file's text). A tool's own error is a `failed` row. A record is a response file for tool calls too.
- A policy row: `{"request": "invoke", "server": "<server>", "tool": "<name>"}`, both needed. The input is not matched.
- There is no connector to ask, so headless takes the Program's word for `.reads`, and a note in HOST.md says that a page may ask where `wb run` did not.

## The dialog

A tool call has words of its own: the connector, the tool, and the input written out over lines, whole, with every escape rule a body has. The button's destination is `<server>: <name>`.

## The wiring, settled (session 117)

Both halves are on `main` (`ac76b9f5`, `d1754691`). What joins them:

**The seam.** `wb-host` has one trait for whoever calls tools in a place, and one function that says who that is for a `Place` (`None`: nobody). The Claude artifact's `mcp` is its first implementation. The trait is what the core needs and no more: why a request is refused before anything is asked; what a listing's reply says of the request's tool; the call as text; what the call's reply comes to. It takes and gives text and neutral types. The core calls the trait and never names `mcp_artifact` or `Place::Artifact` for a tool. `ClaudesOwn` is the adapter's reason, not the core's: the adapter answers "not offered". The client of leaf `MoXT4z` is a second implementation, and leaf `r6A3zO` puts asks behind the same function. Headless has no caller today, and keeps answering from `respond` and its rows; a place with no caller that is not headless is `.notOffered`.

**What a call is held for travels with it.** `wb_host::writes(request)` cannot say that a `.reads` is unproven, since that is learned at run time. So a call carries its judgment, made once, from the listing on: *passes*, *held as a write*, or *held as an unvouched read*. The wait for the store, the limit, the dialog's words, *Send all* and the reading of the reply all use that judgment, and none of them asks `writes(request)` again for a tool call. A reply to an unvouched read is read as a write's: it may have been done.

**The listing.** A request of its own to the page (the server's name and a tag) and an answer of its own. It is not logged, not counted and not remembered by the editor core, since asking twice is harmless. One listing is out for a server at a time: calls to that server made meanwhile wait for it, and go on in the order they were pushed. When it comes, a call that a branch left behind is dropped, as `release_writes` drops one. A listing for a run that was replaced is dropped by its tag. The page always answers one, within its own time limit.

**Lost workers.** A `.writes` the editor core does not remember never left: `.declined`, as today. A `.reads` that is lost is always `interrupted`: whether it was vouched for died with the worker, and an answered read is not remembered.

**A run that is lost and not recovered** (`TEXT_AFTER_LOSS`) waits for the person where the Program calls tools, as it does for endpoints.

**The page.** A request handed to the page says which performer it is for, in the record and not by an empty string. The core reads what every performer that answers in text says through one export, since the tag names the request; an ask and a tool call share it.

## What must never happen

- A tool that changes something is called and nobody was asked, a `.reads` in the text notwithstanding.
- The person reads one input and another is sent (key order aside).
- A call is told `.refused` and it was done, or may have been.
- A Program reaches the page's own store, or a tool that is none of its constants.
- An edit, a restart, a lost worker or a second listing calls a tool twice for one yes.
- A call gets two outcomes, or none: with no `mcp`, a listing that never comes, a branch while it is out, or a worker lost while it is out.
- An outsider's page hangs.
- A read a connector vouches for asks each time.

## Two halves

| Half | Owns | When |
|---|---|---|
| **Headless** | the types, the effect row, the capability and its scopes, `wb-host/src/tool.rs` (the constant, the request, the result), the checks, `respond`, the rows, the policy, the record on every engine, the declaration, HOST.md | first |
| **The page** | `wb-host/src/mcp.rs` (the call, the listing and the reply read), `web/tools.js`, the dialog's words; then the listing's wait, the hold of an unproven read and the wiring | the first part beside the headless half, the wiring after it lands |

## Passed over, and when to pick it

| Decision | Instead, if |
|---|---|
| An unproven read is held for the person | many connectors turn out to give no hints and people click through: then trust `.reads` for a connector the person has allowed once |
| A mismatch is not refused outright (`.failed`, "declare it `.writes`") | the kit should stop authors, not ask viewers; it would leave a viewer with a page that cannot work |
| The kit does not ask for the connector's consent ahead of the first call, so a first read may show the kit's dialog and then the shell's | the shell's `permissions` can be declared by a page (it is not in the list of capabilities today) |
| No typed input from the tool's schema | the `json` package's friction shows in slice 5's legs |
| `.failed` words for a connector to be reconnected, not a new `Refusal` | Programs need to branch on it |
| Files as arguments (`$file`), local servers' extra prompts and live watching (`watchTool`) are not designed | a workbench needs one |
