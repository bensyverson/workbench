# wb-live: what a live run needs of this machine

What `wb run --live` ([bench/HOST.md](../../bench/HOST.md) `[host.live]`, `[host.live-models]`, `[host.live-tools]`) reads and runs: the person's settings file, the system's `curl` as a child process, and a local MCP server as another. The rules (the request a `Fetch` makes, the binding of a secret to an origin, the echo search, the outcomes) are pure and in [wb-host](../wb-host/README.md); this crate holds the I/O. Native only in use, with no dependency outside the workspace.

## API

| Item | Does |
|---|---|
| `Curl::new(vars, withheld, limits, scratch)` | the transport (`wb_host::live::Transport`): `vars` is this process's environment, filtered here; `withheld` names variables never passed (those that hold secrets); `limits` is the connect time (the time of the whole exchange is each request's `time`); `scratch` is where a request's body is written, in a new `0700` folder removed after it |
| `Curl::present()` | whether there is a `curl` and `curl --version` runs |
| `load(named, env)`, `settings_path(env)` | the settings, `secrets`, `models` and `servers`: the file named, which must be there, else the default one, which may be missing |
| `every_server_is_given(name)` | whether a variable is one every server gets, so that no row's `env` takes it from another |
| `Local::open(Spawn)` | a local MCP server (`wb_host::mcp::Server`): started and its tools listed. `Spawn` is the row's name, command and variables with their values, this process's environment, the variables withheld, the run's secrets and `mcp::Limits` |

## Invariants

- `curl` is found once, in the absolute folders of `PATH` alone, and run by its whole path.
- `-q` is the first argument, and the config is on stdin: no value is in `ps`.
- Nothing of a response is written to a file: its headers come back on stderr, its body on stdout.
- `url` is the config's last line, so a config read in part asks nothing.
- No redirect is followed, no certificate check can be turned off, and `send` returns: `curl`'s own limits (`max-time` is the request's `time`), then a kill.
- No message holds what `curl` printed or a value of the request.
- A time limit is said as `no answer in time`: `wb_host::mcp` cancels a legacy call by those words (a test holds them).

A local server:

- Its program is an absolute path or a name in an absolute folder of `PATH`, run with no shell, in `HOME`.
- Its environment is what `child.rs` names, the proxy's and certificates' variables and the row's; stderr is dropped.
- No call waits on it past its limit: a thread writes and a thread reads, and neither is joined.
- Dropping it closes its stdin, waits `limits.end`, then kills it. `process::exit` drops nothing: drop it first.
- A process the server started itself is not killed.

The tests' MCP server is `tests/it/mcp_server.rs`: the test binary run again, filtered to `serve`; `command(modes)` and `http(modes)`. `wb-cli` takes it by `#[path]`, beside `server.rs`, at the root of its test crate.

A `wb` that is killed (Ctrl-C included) removes nothing: a request's body stays, in its `0700` folder of the temporary folder.

## Traps

- **A test server's reply holds the secret where none was expected** → a row variable's value is a secret, so a server that prints its environment is held; print it changed. (confirmed 2026-12-22)
- **A TLS test against a plain loopback server ends "no answer in time", not a handshake failure** → the server must answer the hello with plain bytes; one that waits for a request line waits out the limit. (confirmed 2026-12-22)
