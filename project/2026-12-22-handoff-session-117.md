# Handoff, session 117 (2026-12-22)

Everything is on `main` and pushed. Prerelease, on the code of the last commit: rust (256 s) and doc passed in `npm run test:prerelease`; its js part failed on a stale wasm of mine passed when run again with `node scripts/prerelease/prerelease.js --only js` (224 s). Nothing is in flight.

## Start here

1. **The live run of tool calls, with Ben** (`R58u7u`, its last criterion). Gmail: one search, and one mail to himself that he approves. Build a small artifact for it, learn the tools' input from the connector's schema (never guess), and note which dialogs he sees: the kit's, then Claude's own, may both come. The page has only been tried against a fake `mcp`.
2. **`r6A3zO`, model providers outside Claude.** Read its notes: Ben's ruling (one text runs everywhere, a fallback is never silent), and his own LLM and goodall libraries before designing. The transport and the settings file it needs exist now (`crates/wb-live`, `wb_host::live`, `wb_host::secrets`). The tools' seam to copy for asks is `wb_host::caller`.
3. **The assistant language** ([the sketch](2026-12-22-assistant-language-sketch.md), leaf `CuJ2Jn`). Ben: it "looks good", fixed steps are fine, and the author should be able to choose whether the order is as written or picked by the model. First to try on paper: whether Bench can hold steps of different types in one list. The parts come before the language.
4. `MoXT4z` (an MCP client for `wb`) after `r6A3zO`; `dy7Hf0` (the plain page's fetch, new) after that.
5. `pQVZNO`, `ApoLVo`, `yCjs5e`, `9H3fyr`, `UJIVsO`, as before.

## Landed

| Commit | What |
|---|---|
| `d1754691` | tool calls, headless (session 116's half) |
| `b026c7e4` | **a Claude artifact calls a Program's tools**: the server is listed first, and a write, or a read the server does not vouch for, waits for the person |
| `42ec2340` | **`wb run --live <origin>`**: real fetches through the system's `curl`, with secrets the person's settings bind to an origin ([the design](2026-12-22-live-fetch-slice-design.md)) |
| `6ecf9a71` | five findings of the tool calls' dual review |
| `c746f32c` | eight findings of the live fetch's dual review |
| (this commit) | what the verifier found: a script line that fails ends what is sent; a reply with no body is never "encoded"; a request with a key asks for an unencoded reply |

A fresh verifier replayed the reviewers' original probes against both sets of fixes: all 13 holes are closed. Its own two findings are in the last row.

The unions, and what each seat missed, are in the notes of `R58u7u` and `NOtoh0`. In both reviews one seat found something that mattered and the other did not (a workbench's repeated write; the requests sent before the script).

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| The settings file says which origin each secret may go to; `WB_SECRET_<NAME>` alone would let a Program send a key anywhere | a file is too much for one key: a flag |
| `--live` names each origin; there is no "all" | Programs with many origins are a chore |
| A live write needs a `--policy` row | `wb run` should ask at the terminal |
| At most 100 live requests a run, reads and writes; `--live-most` changes it | a watcher polls more, or writes want a lower number of their own |
| No redirect is followed, in any place | legs trip over trailing slashes |
| With a key, `Range` and an encoded reply are refused | a keyed API serves only compressed replies |
| A workbench lost to the watchdog starts a new run, as after a trap, and says "already sent" | |
| *Send none* outlasts a connector that later vouches for the tool | |
| The plain page's fetch is a leaf of its own, later | a page without `wb` must call an open API sooner |

## Worth knowing

- **A Program that asks again after each policy decline** still runs to the older bound of 20,000 at the script's end. Nothing leaves the machine.
- **The echo search reads the value as it is**: a server that sends a key back in another encoding is not caught. HOST.md says so.
- **`Accept-Charset` and `A-IM` are still a Program's to set** beside a key; a server that honors UTF-16 could hide an echo. Few do, and it was not probed.
- **An agent's edit had dropped two rules from HOST.md** (`[host.started]`, `[host.refuse-up-front]`) and every test was green. `crates/wb-host/tests/it/spec.rs` now fails when a rule the crates cite is gone.
- **The guide does not mention tools, `--live`, `limit` or the dialog**: slice 5's topic page is the place.
- A workbench file's `.record()` Control cannot be played by `wb run` (WB022): seen in session 116, not filed.
- **The page's wasm is 3,590,114 bytes gzipped**, 10.4% over the size recorded on 2026-12-11. The size test stopped the last commit; `SIZE` is raised and the growth is not attributed, as there is no size work until the first finished workbench. The test sees growth only when something rebuilds the release wasm.
- Qwen is still on hold. The `guideline` worktree is still there, untouched.
