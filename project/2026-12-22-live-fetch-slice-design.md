# Live fetch and secrets: slice 6 of stage 8a, settled (2026-12-22)

Leaf `NOtoh0`. It applies [the stage 8 design](2026-12-18-network-and-agent-workflows-design.md) (section 4, and row 7b: the system's `curl` as a child, ruled by Ben 2026-12-21) to the code at `d1754691`. Decided by the main thread, session 117; the last section says when Ben would pick otherwise. Readers it must serve: a watcher of a public page (no secret, only reads), a currency converter with a key in a header, a script that files an issue (a write with a bearer key), and the model providers of leaf `r6A3zO`, which use the same transport and the same secrets.

This slice is **`wb run --live`** alone. The plain page's fetch is a leaf of its own, after the model providers: most services refuse a browser's cross-origin call, and a page needs a place for a person to type a key.

## What changes against the stage design

**A secret's value is bound to its origin by the person, not by the Program.** The stage design reads the value from `WB_SECRET_<NAME>` and sends it to the origin of whichever endpoint names it. But the Program writes both the name and the origin, so a Program that says `Endpoint(origin: "https://<elsewhere>", auth: .bearer(key: Secret(name: "<a name you have set>")))` would be sent the key. So the person's settings say where each secret may go:

```
{"secrets": {"<name>": {"origin": "https://<origin>", "env": "<VARIABLE>"}}}
```

- The file is `$XDG_CONFIG_HOME/wb/settings.json`, else `~/.config/wb/settings.json`, or the one `--settings <file>` names. It holds no value, only the name of the environment variable that does. An unknown key refuses the file.
- An endpoint whose secret has no entry, whose entry names another origin, or whose variable is empty or not set stops the run before anything runs (exit 4). The message names the secret, the origin and the variable, never a value.
- A value is 8 to 8,192 visible ASCII characters. Shorter, the echo search below would match by chance; a line break or a control character would write a second header.
- Leaves `r6A3zO` (which model a tier is) and `MoXT4z` (which server a name is) add their own keys to this file.

## The command

`wb run <file> --live <origin>` performs the Program's fetches to that origin for real. It is repeatable, and there is no word for "all of them": a Program edited to call one more origin does not reach it until the person names it.

- An origin the Program has no endpoint for is refused (exit 4), with the origins it has.
- **What answers a request, in order:** a queued `respond`; for a live origin, the network; else a row of `--responses`; else `.notOffered`. So a script can play one service and call another.
- **A write needs a `--policy` row**, since nobody can be asked: a write to a live origin with no policy, or that no row allows, is `.refused(why: .declined)`, and a note says which row would allow it. Without `--live` the policy rules stay as they are.
- **The wall clock starts at the real time**, unless `--now` says otherwise. T still moves only by `wait`: a request takes no T, and the command that led to it answers when the reply is in.
- `--deny host.net.call` wins over `--live`.
- **The store file is written before a write leaves.** Today `--store` confirms from memory and writes at the end. With `--live`, the kept values are written to the file first, and a file that cannot be written makes the write `.failed`, unperformed ([host.effect-when]).
> **Added after review (2026-12-22).** One `wait` sent 704 writes, or 12,288 with a fan-out, so one run sends at most
> 100 requests (`--live-most <n>`), past which each is `.refused(why: .limited)`. With `--live`, what the opening asked
> for waits for the script's first line though `--diagnostics` or `--layouts` runs before it. The store file is synced
> before it is renamed into place for a live write.

- The record is as without `--live`: a replay calls nobody, and a recorded live run is a response file.

## The transport

One trait in `wb-host`: a request (method, URL, headers, body, the most bytes to take) in, a response or a reason out. `wb-host` builds the URL and the headers, resolves nothing and knows no process. A new crate, `wb-live`, has the settings and the `curl` child; `wb-cli` joins them. The provider leaf reuses the trait.

`curl` is run as `curl -q -K -`, with everything else in a config on its stdin, so no value is in `ps`. Probed with curl 8.7.1 on macOS against a loopback server (2026-12-22, a throwaway script; each row below becomes a test):

| Rule | Because, as seen |
|---|---|
| `-q` is the first argument | without it `~/.curlrc` added a header to the request |
| the child's environment is cleared but for `PATH`, `HOME`, the `https`, `all` and `no` proxy variables and the certificate ones | `SSLKEYLOGFILE` writes the session's keys to a file; the secret's own variable is not the child's business |
| `noproxy = "*"` for an `http` origin | with `http_proxy` set, a request to loopback went to the proxy, key and all |
| `proto` is `=https`, or `=http` for this machine | anything else exits 1 |
| `globoff`, `path-as-is` | `/a[1-3]/{x,y}` then went out as written |
| `Content-Type:` and `Expect:` are blanked where the Program set none | `data-binary` adds a form's content type |
| a header with an empty value is written `<name>;` | `<name>:` removes it |
| `user-agent` is `wb/<version>` unless the Program sets one | some services refuse a request with none |
| the body is a file in a new `0700` folder, removed at the end | a config string cannot hold a NUL |
| `dump-header` goes to that folder, and the last block that is not a 1xx is read | trailers follow the headers after a blank line |
| no `location` | a 302 to another origin came back as itself, unfollowed |
| `connect-timeout` 30 s, `max-time` 120 s | a hang must end |
| `max-filesize`, and the reader's own cap at the blob's limit | `max-filesize` stopped an endless chunked body (exit 63); older versions check only the header |

> **Corrected in the build (2026-12-22).** `dump-header` goes to `/dev/stderr`, not to the folder: a response that
> echoes the key would otherwise put it in a file. The folder holds the request's body alone. A `head` takes no
> `max-filesize` (curl 8.7.1 exits 63 on the length a HEAD only tells). A header value of spaces alone is written
> `<name>;` too: `<name>:   ` removes it. A TLS handshake that stalls is a time limit (28), not a failed handshake.
> Settings are asked only of the secrets of origins `--live` names, so a script can still play another service.

> **Changed after review (2026-12-22).** `curl` is found once, in the absolute folders of `PATH` alone, and run by
> its whole path: by an empty or relative entry, a `curl` beside the workbench was run and given the key. Only spaces
> and tabs make a header value empty. `curl` adds `accept: */*` to a request that sets no `accept`.

Certificates are always checked. There is no flag to turn that off.

**A redirect is not followed, to any origin.** The response is `.done` with its 3xx status and its `location`, and a Program that wants it asks again. One rule for every origin is easier to rely on than "the same origin only", and a browser cannot follow only those.

**A host that is missing `curl`** refuses `--live` before anything runs.

## Outcomes

| What happened | Outcome |
|---|---|
| a response, whatever its status | `.done` |
| a host not found, a connection or a TLS handshake that failed (5, 6, 7, 35, 60) | `.failed`, in words; nothing was sent |
| a time limit, a broken or empty reply (18, 28, 52, 55, 56), any other exit | `.failed`, in words; for a write, `; it may have been done` |
| a body past the limit | a read: `.refused(why: .tooLarge)`; a write: `.failed`, saying that it may have been done |
| the value of the secret anywhere in the response's headers or body | `.failed(why: "the response held the secret")`, for a write with `; it was sent`; nothing of the response is kept |

> **Changed after review (2026-12-22).** Exit 1 is not "nothing was sent": a reply with no status line gives it after
> a write has left, so it may have been done. 5, 6, 7, 35 and 60 end before the request is written. To an endpoint
> with an `auth`, a response with a `content-encoding` other than `identity` is `.failed`, since the search cannot read
> it; `Accept-Encoding` is refused everywhere, and `Range` and `If-Range` with an `auth`.

The words are the kit's own, from the exit code: what `curl` prints is never repeated. The echo search is for the value as it is; a server that sends it back encoded is not caught, and HOST.md says so.

## What must never happen

- A secret's value in the record, the store, a bundle, a row, a note, an error, `ps`, the child's environment or a file.
- A secret sent to an origin the person's settings do not give it, or in a request the run's list does not cover.
- A request to an origin no `--live` names, or any request on a replay.
- A write with no policy row that allows it, or before its kept values are in the file.
- What leaves differs from the request that was judged: another host, path, header or method, by a redirect, a config file, globbing, a proxy or `curl`'s own defaults.
- A write told `.refused`, or told nothing was sent, that may have been done.
- A command that never returns.

## Tests

A loopback server in the test itself (`std::net`), never the real network. **The canary**: a random value in the variable, a run with a read, a write, an echo and a failure, `--record`, `--store`, `--out` and `wb bundle`; then every file made and every byte printed is searched for it. The search is first shown to find a value planted on purpose. The rest is a red test for each line above and each row of the transport's table.

## Passed over, and when to pick it

| Decision | Instead, if |
|---|---|
| The settings bind a secret to an origin | setting up a file is too much for one key: then `--secret <name>=<origin>` on the command line |
| Only `env` says where a value is | a person wants the Keychain or a file: a second key beside `env` |
| `--live` names each origin | a Program with many origins is a chore to run: a policy file could list the reads too |
| A redirect is never followed | legs trip over trailing slashes: follow a GET within one origin |
| `wb run --live` does not ask at the terminal; its stdin is the script | `wb job` or a person at a prompt needs it |
| 120 s for a whole request | a model's answer takes longer: the provider leaf gives the transport its own limit |
