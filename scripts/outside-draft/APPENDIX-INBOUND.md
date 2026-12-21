# Appendix to the draft: a request that comes in

*For the drafters; blind legs are not given this page (`setup.sh` does not copy it). Nothing here is built or scheduled. Ben, 2026-12-21: "I want the ability to create a little server in Bench as well at some point", and the ruling that 8a must not shape a request, response, status, headers or body so that only a caller could use them.*

## The sketch

A request arrives as a logged input; the Program pushes the response on an output; a replay reads the log and opens no socket.

```
fn step(st: inout <State>, p: <B>, <asked>: [Request max <n>], <answers>: inout [Reply max <n>]) {
  for <r> in <asked> {
    <answers>.push(Reply(to: <r>.id, status: <n>, headers: [...], body: <body>))
  }
}

record Request { id: …, method: Method, path: String, query: [Query max 16], headers: [Header max 16], body: Blob }
record Reply { to: …, status: int, headers: [Header max 16], body: … }
```

Reused as they are: `Method`, `Header`, `Query`, `status: int`, `Blob` for a body, the outcome shape for "was it sent".

## Names and fields that fit only a caller

| Draft name or field | Why it fits only a caller | Proposed change (before slice 1) |
|---|---|---|
| `Fetch` | It is the act of calling: an inbound request cannot be a `Fetch`, and `Request` is left for the inbound side only | Keep `Fetch` as the outbound request's name, and never call anything outbound `Request`. Reserve `Request` for inbound |
| `Fetch.to: Endpoint` | An inbound request has no destination | None: it is the one field that should differ. Keep it off the shared parts |
| `Fetch { method, path, query, headers, body }` inline | Five fields an inbound request repeats, with no shared type to name them | Make them one record (`Message`-like: method, path, query, headers, body) that both `Fetch` and `Request` hold, or accept the repetition and keep the field names identical |
| `Fetch.body: String` | An inbound body is bytes that may not be text; `Response.body` is a `Blob` already, so outbound and inbound disagree | One body type both ways for received bodies (`Blob`); for a body the Program makes, a union of text and bytes (or `Bytes` with `.utf8`), used by `Fetch` and `Reply` alike |
| `Response { status, headers, body: Blob }` | It is a received response: a Program cannot make a `Blob` (A100), so a server cannot build one | Keep `Response` for received; let `Reply` take the made-body type above. Or make `Response.body` that union, with `.blob` what a received one holds |
| `Response.headers: [Header max 32]` against `Fetch.headers [Header max 16]` | Two caps for one type | One cap for both |
| `Fetch.want` | Asks which received headers to keep; a server keeps a request's headers by the same rule but has no request of its own to say it on | Say it on the listener (the server's constant), with the same field name |
| `Fetch.tag` | The caller's own label for telling outcomes apart | Fine: keep it off the shared parts |
| `Header`, `Query`, `Method` | Fit both | None. `Method` needs `options` for a server that answers preflight |
| `Endpoint { origin, auth, limit }` | A server's constant is an address it listens on, with what it requires of callers | A separate constant (a listener). `Auth` is named for proving who *we* are: keep `secret()` general, and do not give `Auth` a meaning that bars checking an inbound key |
| `secret("<name>")` only in `auth:` | A server must compare an inbound key with a secret it never sees | Say the rule as "a secret is used by the host, never read", and leave room for a listener's `auth:` |
| `Limit { perRun, perMinute, tokens, bytes, seconds }` | `perRun` of a long-lived server is meaningless; `bytes` there is the most a request body may be | Fine for destinations; a listener gets its own limits. Do not reuse `Limit` for it |
| `Refusal` | "The host did not perform your request" fits "the host could not send your reply" | None |
| `host.net <origin>` scope | Names outbound only | Name the capability for its direction now (`host.net.call`), so listening is a second scope and not a change of meaning |
| `--responses <file>` | Answers to calls out; a server test needs a file of requests in | Fine. A server gets a `request` verb and its own file; do not call this flag `--net` or `--replay` |
| `[host.outcome-port]`, one output and one input per type | An inbound request is an input with no output that asked for it; the reply is an output whose outcome is optional | The pairing rule (A098) is stated for requests the Program pushes; inbound is a different row |
