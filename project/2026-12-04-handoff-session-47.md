# Handoff: session 47 (2026-12-04)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Ben asked for Sonnet implementers and reviewers, with Opus for design and discovery only.

**Bench now parses, checks (types and flow) and runs in Rust, natively and in the page.** The JS Bench parser is retired. The IR is designed and its leaves are imported.

## Next

1. **`96pzxU` the page slice: Ben's look.** The page is published privately at https://claude.ai/artifact/W8Du6bgREgsBTf7DuTQ3jJ. Its file copy is `target/page-slice/demo.html` (rebuild per the leaf's note). **Ben confirmed the artifact loads and shows the plot.** The `file://` copy works too. After the handoff, Ben found the caret drifting below the text further down the file, fixed in `763b85c3` (styled spans could make a highlighted line taller than 20 px) and republished; he has not yet confirmed the fix. His first `?trace` readout, on a 13,547-character file: wasm call 1.0 ms, worker to page 6 / 9 ms (median / p95), apply frame 2 / 3 ms. Its event-time rows mixed two clocks, also fixed in `763b85c3`. Still needed: errors shown in place, and his `?trace` run on 10,000 lines for the 37 ms key trip. Then:
   - declare the `downloads` capability so the page's download works in the artifact;
   - run the Japanese IME check (at the machine, not over VNC).
2. **Review the unreviewed code** (review.md triggers are past):
   - `4ad099ee`, the page slice: about 4,000 lines across wb-abi, wb-core, wb-wasm, wb-bundle and web/;
   - `a2b75d72`, bench-eval's iterative drop, equality and hashing, and the stack byte guard.
3. **`gJ6zjb`, finish the blind leg.** Both legs passed (`legs-r8/*/REPORT.md`), and the leaf's note lists what is left:
   - the findings doc;
   - a tip for a local shadowing a core name (A007, TDD);
   - widening `check-r8-run.mjs` to compare the tracer against the ports' goldens;
   - the `toF64`-against-JS-`Number` gap.
4. **The IR leaves under `T986AZ`**, in order: `9AFXVg` bench-rt (its note carries the JSON fixes from review), `5FwEX1` vec2f/vec3f/vec4f, `C78yWx` ir-core, then lowering, the interpreter (`2FKOvh`: **built with frames on the heap, no host recursion**, see below) and parity.
5. **Tooling leaves:**
   - `6h14OX` `wb bench format` (parse now returns its tokens, comments included);
   - `iqP7bZ` warnings in check;
   - `ucnilJ` `wb bench fix`.

## Waiting on Ben

- ~~The 1 MB gzipped budget~~ **Ruled (Ben, after the handoff was written):** 1 to 2 MB gzipped is fine; keep the bundle as small as possible (opt-level z and wasm-opt stay worth trying). Recorded in the migration plan.
- **The page's engine in the browser.** A recursive tree-walker gets only 2 to 4 nesting levels per call at full depth, because V8's call stack is about 1 MB. Ben: "we'll need the interpreter without recursion. Or we just always compile to wasm." The main thread recommended building the IR interpreter with heap frames first, as the debugger's source and the oracle, and wasm codegen from the same IR when speed asks. Ben has not answered that recommendation yet. The stopgap is in place: a RangeError reports as a `depth` trap and restarts the core.

## Ben's rulings this session

- **f32 vectors are spelled `vec2f`, `vec3f`, `vec4f`** (`[decide.vectors-f32]`).
- **The JS originals are held within a tolerance, not bit for bit.** Bench is bit-exact Bench to Bench. Recorded in the migration plan and on `u4I3xT`.
- **Agreed:**
  - `wb bench` stays a subcommand;
  - `wb bench format`, warnings inside `check` (no lint verb) and `wb bench fix` (safe and suggested fix-its) are filed.

## What landed (all on `main`, pushed)

| Commit | What |
|---|---|
| `e30a4627`, `6ccbed74` | The two reviews of session 46's unreviewed code: the depth cap holes (`?` on types, JS `else if`, JS string nesting) and seven checker fixes |
| `d706123f`, `2322140e` | The flow pass (A048 to A053), reviewed: narrowing, definite assignment, all-paths-return, must-mark with a `try` fix-it, one place per call |
| `48e7c1ca`, `fb450de8` | bench-eval (reference interpreter), wb-commands and the `wb` binary (`wb bench check`, `wb bench run`), reviewed, with four fixes |
| `e776d700`, `38b710ef` | The Bench IR design (`project/2026-12-04-bench-ir-design.md`) and its leaves; vec2f |
| `da50f490` | Ben's tolerance ruling |
| `f087d40f`, `0c746e7b` | The three ports match their JS originals; the JS Bench parser, its tests and spike/rust are retired |
| `a2b75d72` | bench-eval never crashes and never stops short of its budgets (unreviewed) |
| `7799ba8c`, `de7db20e` | The round 8 harness and its two blind legs |
| `4ad099ee` | The first page slice (unreviewed) |

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| bench-eval ran in parallel with flow | waiting for flow | — (it worked) |
| `[decide.inout-copies]`: storing or returning an inout parameter copies it | the flow agent's literal refusal | if Ben wants inout values never to escape even as copies |
| `[decide.changing-call-reads]`: `xs.push(xs.count)` is fine, and a `default:` entry is part of the change | refusing it under one-place | — |
| `[decide.narrowing-parts]`: a change to a part keeps the whole's narrowing | the spec's "contained in it" | — |
| The A046 fix-it is withheld when the line holds a call; `5.min(2.5)` checks as `min(5, 2.5)` | always removing the line; refusing the receiver | — |
| IR proposals accepted: `[decide.int-pow]`, `[decide.trap-names]`, `[decide.budgets]` | waiting for Ben | if Ben wants different budget units |
| `{x:.n}` allows 0 to 100 decimals, as toFixed | unbounded | — |
| A stack byte guard replaces NEST_CAP; native hosts run on a stack sized to the budget; wasm links 24 MiB | a count cap | — |
| Browser stopgap: a RangeError becomes a `depth` trap and a restart | a wasm-only nesting cap | until the heap-frame IR interpreter lands |

## Reviews and tests

- **Reviewed:** ov4De3, Ge2XNS, 92V5IG (flow) and nyE9h1 (bench-eval). **Not reviewed:** `a2b75d72` and `4ad099ee` (above).
- **Fast suite:** green on every commit. JS has about 6,350 tests and takes 26 to 57 s under agent load. Rust has about 1,100 tests and takes 6 to 18 s; the deep-value tests add 2.4 s.
- **Prerelease at wrap-up:** JS passed 68 of 68 (69 s). Rust's ignored tests first failed on one: bench-eval's `measure`, a measuring tool that panicked without `WB_STACK_KB`, and cargo stopped there. It now returns early, and all 10 ignored Rust tests pass.

## Open

- **From session 46, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`.
- **The pre-commit hook runs `cargo test` before a release wasm exists,** so wb-wasm's size test skips there.
- **Stale worktrees:** the 15 from earlier sessions remain under `.claude/worktrees/`. This session's are all removed.
