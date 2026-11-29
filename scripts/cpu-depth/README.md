# scripts/cpu-depth: the depth budget's measurement

The CPU tier's depth budget (call nesting; [the CPU tier draft](../../project/2026-11-27-cpu-tier-draft.md), section 5) must trap before any engine's own stack runs out, in the reference interpreter as in emitted JS, so both trap at the same call. The interpreter recurses in JavaScript several frames per Kernel call, so it binds. This tool measures how deep a CPU-tier recursion (`down(n) => 1 + down(n - 1)`, a helper called from a `tier: "cpu"` slot) the interpreter runs before the engine throws, and the default is set at half the smallest figure (`DEFAULT_BUDGET.depth` in [kit/ir/trap.js](../../kit/ir/trap.js)), leaving the rest of the stack to whatever host code calls in.

```sh
node scripts/cpu-depth/measure.js                     # V8, under this node
node scripts/serve/serve.js 8791                      # then, in a browser or sleepy:
sleepy open http://127.0.0.1:8791/scripts/cpu-depth/page.html --name depth
sleepy query --session depth --selector '#out' --format text
sleepy close depth
```

Each prints `{ engine, interp, default, emittedAtDefault, interpAtDefault }`: `interp` is the deepest depth the interpreter reached (the slot's Kernel at depth 0), `default` the current default, and the two booleans whether each backend runs a recursion that deep without the engine stopping it. [`probe.js`](probe.js) is browser-safe and does the work; `measure.js` and `page.html` only run it.

## Records

| Date | Engine | `interp` | Default set |
|---|---|---|---|
| 2026-11-29 | V8 14.6 (node 26.13.1) | 744, 752 on a rerun (JIT state moves it) | 372, half of 744 |
| 2026-11-29 | JavaScriptCore (sleepy's WebKit, AppleWebKit/605.1.15) | 3584 | |
| — | SpiderMonkey | not measured: no engine at hand | |

Rerun this when the interpreter's call path changes (kit/interp's `run.js`, `exec.js`, `eval.js`, `calls.js`), and measure SpiderMonkey when a Firefox is at hand.

## Traps

- **A worktree agent cannot run `sleepy eval --file` (refused as eval), nor a `python3 -` heredoc** → have the page write its result into an element and read it with `sleepy query --selector --format text`, as `page.html` does; run edit scripts from files. `sleepy` needs the sandbox off. (confirmed 2026-11-29)
