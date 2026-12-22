# Handoff, session 119 (2026-12-22)

Everything is on `main` and pushed. Prerelease passed whole on `97b0e406` (`npm run test:prerelease`: js 376 s, rust 262 s, doc 23 s). Nothing is in flight.

## Start here

1. **The run half of the MCP client** (`MoXT4z`): `wb run --live server:<name>`. Its last note is a whole brief for one Sonnet agent. The design is [here](2026-12-22-mcp-client-slice-design.md); the protocol and the child process are on `main` and nothing calls them yet.
2. **Then one dual review**, two Sonnet seats, of both halves against the design's "What must never happen", with `2f48c75c` in the same brief. Not independently reviewed yet: `2f48c75c` (the fixes, by the main thread) and `97b0e406` (the protocol half, built by an agent, read whole by the integrator, who then widened the legacy fallback).
3. **Then a real server of each kind**, by the main thread, before `MoXT4z` closes. Test first what the test server cannot show: an older HTTP server that closes its event stream before the answer.
4. **With Ben, the live run of tool calls** (`R58u7u`): [Mail desk](https://claude.ai/artifact/RcfkZv7idz2XnKVXDPNRj3), one search and one mail to himself. Record which dialogs came, and in what order.
5. **With Ben, the live run of a model** (`r6A3zO`, its last criterion): a local model server and one hosted key.
6. Then `dy7Hf0` (the plain page's fetch) and `CuJ2Jn` (the first dogfood of stage 8a). `r6A3zO` blocks both in `job`, but only its live run is open: no code waits on it.
7. `pQVZNO`, `ApoLVo`, `yCjs5e`, `9H3fyr`, `UJIVsO`, as before.

## Landed

| Commit | What |
|---|---|
| `7da461f2` | the MCP client's design |
| `2f48c75c` | what the dual review found in asking a person's own models |
| `97b0e406` | `wb_host::mcp`, `wb_live::Local`, and the answer on steps in one list |

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| **`--live server:<name>`, each server named**, as for origins and unlike `models` | it is a chore: `--live tools` |
| Servers start, and list their tools, before the run opens, so a wrong tool name stops the run at once | starting is slow and most runs call no tool |
| A `.reads` the server does not vouch for needs a policy row, as a write does | |
| No signing in (OAuth) for remote servers | the servers people want are the hosted ones: a leaf of its own |
| Every variable a server's row passes is a secret, and searched for in answers | people trip over short ones |
| Reasoning a server leaves in the text is cut under `messages` too; where the reasoning came apart, only a whole leading block is | an answer is seen to lose text |
| `--live-most` counts a request that found no server, else a Program that asks again at every failure never ends | |
| A name in a row's `secret` that matches nothing is not repeated: it may be the key | typos are hard to spot |

The design's last table has the rest.

## Worth knowing

- **MCP dropped its handshake** in the revision of 2026-07-28. The client speaks that one and the older kind, and finds out which.
- **Only the server's own process is ended.** One that a package runner or a shell started, and that ignores its closed input, survives; the standard library can end no group of processes.
- **Steps of different kinds sit in one Bench list**, as cases of a union: run, not only checked. An author's own record as a step's result is refused by the rule as read; not run. See the [sketch](2026-12-22-assistant-language-sketch.md), "Who picks the next step".
- A reply with a lone surrogate does not read (parked, in `r6A3zO`'s note).
- The guide still mentions none of this: slice 5's topic page is the place. Qwen is still on hold. The `guideline` worktree is still there, untouched.
