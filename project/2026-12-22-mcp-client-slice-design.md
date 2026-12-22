# An MCP client for `wb`: slice 8 of stage 8a, settled (2026-12-22)

Leaf `MoXT4z`. It applies [the tool calls](2026-12-22-tool-calls-slice-design.md), [the live fetch](2026-12-22-live-fetch-slice-design.md) and [the model providers](2026-12-22-model-providers-slice-design.md) to the code at `d6e91fa6`. Decided by the main thread, session 119; the last section says when Ben would pick otherwise. Readers it must serve: a triage assistant on a person's own machine (reads mail, sends one), a script that files an issue (a tracker's server over HTTP, with a key), a report over a local database (a child process, only reads, no network), and a watcher with no person there.

What MCP says is from its specification, read 2026-12-22: the current revision, [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning.md), and [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle.md), the last with a handshake. No server was called for this doc.

## What the spec changed under us

**The 2026-07-28 revision has no `initialize`.** Each request carries its version and the client's capabilities in `_meta`; sessions, `ping` and requests from the server are gone. Servers of the older kind are still most of those there are, so the client speaks both: *modern* (2026-07-28) and *legacy* (2025-11-25, and 2025-06-18 or 2025-03-26 where the server answers with one of those; any other answer refuses the server).

## What the person's settings say

One more key in the settings file:

```
"servers": {
  "<name>": {"command": ["<program>", "<argument>"], "env": ["<VARIABLE>"]},
  "<name>": {"url": "https://<host>/<path>", "secret": "<name>"}
}
```

- `<name>` is what a Program's `Tool(server:)` says, by the same rule. A row has `command` or `url`, never both.
- **`command`** is a list, run with no shell. The program is an absolute path, or a bare name looked up in the absolute folders of `PATH`, as `curl` is. A path relative to the folder is refused.
- **`env`** names variables of the person's that the server is given, and nothing holds a value. Each is treated as a secret: its value must be one a secret may have (8 to 8,192 visible ASCII characters), and every answer is searched for it. A setting that is no secret goes in the command (`["env", "<NAME>=<value>", "<program>"]`).
- **`url`** follows a model row's: `http` for this machine alone. `secret` is sent as `Authorization: Bearer`, to its own origin alone, by the rules of [host.secret].
- A settings file names programs that `wb` runs. HOST.md says so beside `--settings`.

## The command

`wb run <file> --live server:<name>` calls that server's tools for real. It is repeatable, and there is no word for all of them, for the reason `--live <origin>` has none: the Program's text names the server, so a Program edited to read from one more does not reach it until the person names it.

> **Changed after review (2026-12-22).** The run is told as it opens which servers are live and what their listings
> vouch for, and judges each call once, before the store's gate: an unvouched `.reads` waits for the store, leaves in
> order among writes and is held back after an edit restarts the run, as any write. The live host has no judgment of its
> own. `wb run` therefore opens the page a second time once the servers are listed. A page's memory of what it handed
> over still goes by the Program's word.

- **What answers a call, in order:** a queued `respond`; for a live server, the server; else a row of `--responses`; else `.notOffered`. `--deny host.tool` wins, and then no server is started.
- **Before the run opens**, each live server is started or reached and its tools are listed, whole. So these stop the run before anything of the Program's is sent: a server the Program has no `Tool` of, or with no row (exit 4); a tool the server does not list (4, with the names it lists that a `Tool` may hold); a variable or a secret that does not bind (4); a server that does not start, answer or read (5).
- **A `.reads` goes unasked only where that listing has `readOnlyHint: true`** for the tool. Else it is held as a write is, and with nobody to ask it needs a `--policy` row; the note says that the Program calls it a read and the server does not. The judgment is made once, from the listing, and the order, the store, the policy and the reading of the reply all use it.
- **A write needs a `--policy` row** and the store's file first, as a live fetch does.
- Each `tools/call` counts toward `--live-most`. Starting and listing do not.
- **120 s for a call; 60 s to start and list**, since a first start may install the server.
- Nothing is sent after a script line fails; the opening waits for the script's first line; a replay starts and calls nobody; a recorded live run is a response file: all as for a fetch.

## A local server

- One child for the run: started before the run opens, ended after the script. To end it: close its stdin, wait 2 s, then kill it. (The spec's SIGTERM between the two needs a call the standard library does not have.) Whatever ends the run ends the child.
- **Its folder is the person's home**, never the workbench's: a package runner looks in the folder it starts in, and would run a program planted beside a downloaded workbench.
- **Its environment** is `PATH` (absolute folders alone), `HOME`, `USER`, `LOGNAME`, `SHELL`, `TERM`, `LANG`, `LC_ALL`, `TMPDIR`, the proxy and certificate variables `curl` gets, and the row's `env`. A variable that holds another secret of the settings is never passed.
- Its stderr is read and dropped. Where it does not start, the message says to run the command by hand to see why.
> **Changed after review (2026-12-22).** A row naming one of the variables every server is given takes it from no other
> server. An interrupted `wb` runs no destructor: a remote session is not ended, and a local server is left to end by
> its closed input ("Whatever ends the run ends the child" holds only where `wb` returns).
> **Corrected in the build (2026-12-22).** Only the child itself is killed. A server that a package runner or a shell
> started for us, and that goes on when its input closes, survives: the standard library can end no group of processes.
> HOST.md says so.

- One message a line. A line that is no JSON-RPC message is passed over, as servers print banners. A line past 4 MiB ends the server.
- **Which kind it is:** `server/discover` first. A result, or an error of the modern kind (-32022, -32021, -32020), means modern. Any other error, or 5 s with no answer, means legacy, and `initialize` goes to the same process; whichever is answered first from then on decides, as a slow modern server may answer late. A process that ends at the probe is started once more and sent `initialize` alone.
> **Changed after review (2026-12-22).** A line that starts with `{`, holds `"jsonrpc"` and does not read (a key twice,
> nesting past the limit) is no banner: what is out gets "did not read" at once. A lone surrogate escape, which
> `JSON.stringify` writes for a text cut inside a pair, is read as U+FFFD, over HTTP and from a model's provider too.

- From a legacy server, a `ping` is answered and every other request gets -32601. Notifications are passed over.
- A server that ends during the run is not started again: the call that was out may have been done, and later calls are `.failed`, not sent.
- A call past its time is `.failed`, and `notifications/cancelled` is sent. Its late answer is never taken for another call's: answers are matched by id, and no id is used twice.

## A remote server

- Each message is one POST by the slice 6 transport, its reply read whole: JSON, or an event stream whose message with the request's id is the answer. A server that never closes its stream ends at the time limit; HOST.md says so. No standing stream is opened, nothing is resumed and nothing is sent twice.
- **Modern first:** `tools/list` with the modern headers (`MCP-Protocol-Version`, `Mcp-Method`, and `Mcp-Name` for a call, encoded as the spec says). A 400 whose body is an error of the modern kind is that error. Any other 400, 404 or 405 means legacy: `initialize`, the session's id kept and sent back, and a DELETE at the end, whose answer nobody reads.
> **Changed in the build (2026-12-22).** A 200 whose first answer is an error of no modern kind means legacy too, and over
> lines so does a result with no `supportedVersions`. A legacy server may close an event stream before its answer and
> expect to be asked to resume: such a call reads as "did not read", which for a write may have been done. A legacy
> `ping` is answered over lines alone. An `initialize` answered 2025-03-26 is accepted, its batches are not read.

> **Changed after review (2026-12-22).** A legacy server that answers 404 to a call with a session has dropped it: the
> call is `.failed` and is not sent again, and the next call opens a session first (the listing is not asked again). A
> legacy call past its time sends `notifications/cancelled`, within the end limit. A 400, 404 or 405 after a good
> `initialize` is said as that status.

> **Changed after use (2026-12-22).** A legacy server built on an old SDK sample answers a session it does not know
> with 400 and an error whose id is null: that drops the session as a 404 does. The JSON-RPC error -32021 is said in the
> words for `input_required`.

- `x-mcp-header`: as the spec requires, a tool whose marks are wrong is not listed, and the marked arguments are sent as `Mcp-Param-…` headers too.
- 401 or 403: the server refused the key, or wants a person to sign in, which `wb` does not do. No OAuth in this slice.

## Outcomes

| What happened | Outcome |
|---|---|
| a result | `.done`, as `wb_host::mcp::result` reads it |
| the tool's own error (`isError`) | `.failed(why: "the tool failed: …")` |
| a result that asks for more input (`input_required`) | `.failed`: the tool wants something this place cannot give |
| a JSON-RPC error | `.failed` with its code; for a write, `; it may have been done` |
| over 1 MiB of text, or a reply past 4 MiB | a read: `.refused(why: .tooLarge)`; a write: `.failed`, may have been done |
| 401, 403 | `.failed`, naming the row |
| 429 | `.refused(why: .limited)` |
| nothing was sent (no connection, a server that had ended) | `.failed`, saying so |
| any other status, a time limit, a broken or unreadable reply | `.failed`; for a write, may have been done |
| a secret's value in the reply, raw or in any text of it once decoded | `.failed(why: "the response held the secret")`, for a write with `; it was sent`; nothing is kept |

*A write* is a tool that says `.writes`, or a `.reads` the server does not vouch for. A server's own words are repeated only for `isError`, marked as the tool's.

> **Added after review (2026-12-22).** A tool listed twice is a read only where every entry of its name says so, the
> entries left out for wrong `x-mcp-header` marks among them. A variable's name is repeated in a message only where it
> has no lowercase letter, since a key pasted where a name goes would be printed.

## The seam

- **`wb-host`** holds the protocol as pure code, with no I/O: the two kinds, the probe, the messages, the listing, the event stream, the outcomes. A session is given what came in and says what goes out. It knows nothing of a child or of `curl`.
- **`wb-live`** has the child: lines out, lines in, a time limit, an end. HTTP is the transport there is.
- **`wb-core`'s live host** is given the servers as one trait: what the listing says of a tool, and a call. It names neither MCP nor a kind of transport, so a test gives it a server of its own.
- This is not the `ToolCaller` of the page, whose caller is asked by text and holds nothing. What the two share is `mcp.rs` and `Listing`. The claim in the tool calls' design that this leaf is a second `ToolCaller` was wrong.

## What must never happen

- A tool that changes something, or that its server does not mark read-only, is called with no policy row.
- A server is started or reached that no `--live` names, or on a replay, or under `--deny host.tool`.
- What is sent is not the judged input, or goes to another server or tool.
- A program is run that the settings do not name: from the workbench's folder, through a shell, by a relative `PATH` entry.
- A key in the record, the store, a row, a note, an error or `ps`; or given to a server whose row does not name it.
- One call's answer is given to another; a call is sent twice; a call gets no outcome, or two.
- A write told `.refused`, or told nothing was sent, that may have been done.
- `wb` hangs, or leaves a child behind, whatever the server does.
- A server's words shown as the kit's own.

## Tests

A server written for the tests, a small program of ours run as the child and also behind a loopback socket, that can be told to be modern, legacy, slow, broken or hostile. The canary run gains a server that is given a key and echoes it. Then, by the main thread, one real server of each kind, before the leaf closes.

## Two halves

| Half | Owns | When |
|---|---|---|
| **The protocol and the child** | `wb-host/src/mcp/`, `wb-live/src/child.rs`, their tests and READMEs | first |
| **The run** | the settings' `servers`, `--live server:<name>`, the judgment, the policy, the canary, `wb check`'s places, HOST.md | after the review fixes of `r6A3zO`, which touch the same files |

## Passed over, and when to pick it

| Decision | Instead, if |
|---|---|
| `--live server:<name>`, each named | it is a chore, and people name them all anyway: `--live tools` |
| No OAuth | the servers people want are the hosted ones that sign in: a leaf of its own, with a place to keep tokens |
| Every variable a row passes is a secret | people trip over a short one: a second list for plain ones |
| Servers start before the run, though it may call none | starting is slow and most runs call no tool |
| A server that ends is not started again | `wb job` runs for days |
| No dependency: the protocol is written here | the spec grows past what one file a concern can hold |
| `secret` is a bearer key alone | a server wants it in a header of its own: `header` beside it |
