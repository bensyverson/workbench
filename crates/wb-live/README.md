# wb-live: what a live run needs of this machine

What `wb run --live` ([bench/HOST.md](../../bench/HOST.md) `[host.live]`) reads and runs: the person's settings file and the system's `curl` as a child process. The rules (the request a `Fetch` makes, the binding of a secret to an origin, the echo search, the outcomes) are pure and in [wb-host](../wb-host/README.md); this crate holds the I/O. Native only in use, with no dependency outside the workspace.

## API

| Item | Does |
|---|---|
| `Curl::new(vars, withheld, limits, scratch)` | the transport (`wb_host::live::Transport`): `vars` is this process's environment, filtered here; `withheld` names variables never passed (those that hold secrets); `limits` is the connect time (the time of the whole exchange is each request's `time`); `scratch` is where a request's body is written, in a new `0700` folder removed after it |
| `Curl::present()` | whether there is a `curl` and `curl --version` runs |
| `load_settings(named, env)`, `load(named, env)`, `settings_path(env)` | the settings (`secrets` and `models`), or their secrets alone: the file named, which must be there, else the default one, which may be missing |

## Invariants

- `curl` is found once, in the absolute folders of `PATH` alone, and run by its whole path.
- `-q` is the first argument, and the config is on stdin: no value is in `ps`.
- Nothing of a response is written to a file: its headers come back on stderr, its body on stdout.
- `url` is the config's last line, so a config read in part asks nothing.
- No redirect is followed, no certificate check can be turned off, and `send` returns: `curl`'s own limits (`max-time` is the request's `time`), then a kill.
- No message holds what `curl` printed or a value of the request.

A `wb` that is killed (Ctrl-C included) removes nothing: a request's body stays, in its `0700` folder of the temporary folder.

## Traps

- **A TLS test against a plain loopback server ends "no answer in time", not a handshake failure** → the server must answer the hello with plain bytes; one that waits for a request line waits out the limit. (confirmed 2026-12-22)
