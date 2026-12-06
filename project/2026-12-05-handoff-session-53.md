# Handoff: session 53 (2026-12-05)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus wrote the two design docs (`wasm53`, `wbd53`) and built bench-lir (`lir53`) and the timeline (`tl53`). Those two Opus builds went against the "Sonnet for build" rule (Ben noticed); every build leaf after them went to Sonnet.

**The compiled path exists end to end, short of the page:** Bench IR lowers to a memory LIR (bench-lir), which runs natively and agrees with bench-eval, and the LIR encodes to wasm bytes that node runs to the interpreter's answers (bench-wasm). Lists, strings and the other heap forms are the next leaf. wb-run gained most of what the JS scheduler had: `wb bench play`, build keys, seams, the timeline, rebuilds and the driver. The data legs' hooks now run on the IR. Three independent reviews found and fixed nine bugs; one was a silent wrong value (bench-ir called the wrong Program's lambda).

## Next

1. **Review first:** `2575a12c` (wb-run rebuilds and driver, about 2,000 lines) and `5dc1db44` (bench-lir lowering, about 3,300 lines) have had no independent review. Also unreviewed: `22d3e7e8` (bench-wasm, but its node test holds it to the LIR interpreter).
2. **`ddZ9zL`: bench-lir lowering, the heap forms** (lists, strings, counts, copy-on-write, the entry codec). The bench-wasm notes are on the leaf. Then `c6jNlE` (the engine in the core) and `p0cCHa` (the 3x speed bar).
3. **`jFFtvF` (decision, Ben): frames and units in Bench types.** This blocks stage 4's spec (`fGcmoH`) and the frame half of seams. The stage 4 design recommends tags on number types that are erased in module code and compared on ports.
4. **Stage 4 leaves under `s1wyR6`**, after `jFFtvF`.
5. **Issues filed today:** `MKqGjz` (needs a ruling: typed-name values of two types compare by magnitude, but MODULES.md says they never compare equal); `0731Sg` (replay misses an init-only rebuild; N010 reused; `run.rs` is 891 lines); `eO3qkh` (bench-lir layout is exponential on doubling types); `UIiTjC` (MAX_FRAMES); `2l5qzg`; `Tzsnle`.
6. **Blind dogfood:** add `wb bench play` to `scripts/bench-pkg-dogfood/rules.md` at the next round. The play verb exists so legs can see `init` and `step` run.

## Waiting on Ben

> **Settled after wrap-up (Ben, 2026-12-05):** Call 1 is A plus a standard `units` module, with tags only on port types and a tagged port refusing an untagged one (`jFFtvF` closed; `fGcmoH` is unblocked). Call 2: wires do not compute. `MKqGjz`: no comparison across types without an explicit conversion. All three are recorded in the stage 4 design doc and MODULES.md. Nothing below waits on Ben any more except a second look at bench-wasm's calls, if he wants one.

- **`jFFtvF`:** frames and units in Bench types (Call 1 of `project/2026-12-05-workbench-files-in-bench-design.md`).
- **The stage 4 doc's Call 2:** may a wire compute? Recommended: not now.
- **`MKqGjz`:** whether MODULES.md or the engines change.
- **bench-wasm's four calls:** taken by the main thread (design doc, "Calls for Ben"). Revisit if you disagree. Q2 (a wasm engine crate) would need your yes.

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| Per-case max spelled in the port type, `[<Union> max <n>, <case> max <m>]`; a held-back record holds back every record after it (`W9qdXg`) | a max on the union's cases; letting other cases overtake | if one union always serves one port |
| A typed-name value is a transparent tagged union in the IR, in bench-rt's form-byte order (`D2OwYp`) | tagging bench-eval's values; refusing | — |
| bench-wasm's four calls (fall back to the interpreter; `wb` stays interpreted; a test-only LIR interpreter; compile per build key) | refuse; a wasm engine crate; node-only tests; compile at publish | see the design doc |
| The wasm encoder may use `trunc_sat`; the lowering still range-checks every conversion first | MVP only | an engine without wasm 2.0 |
| Seams match exactly both ways: kit/seam's leniencies (dropping extra fields, filling defaults, a list into a larger max) are refused | port the leniencies | if composers hit these often; a wire option could opt in |
| A param that build-time constants read rebuilds the Program (`CDuNRA`) | keeping every param live-only | — |
| A build key covers comment and whitespace edits | a token-normalized key | if rebuild churn on comment edits costs |
| JS fast suite: 18 trial-harness files moved to prerelease | shrinking tests | — |
| A value input's default is evaluated at each step | once at start | — |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `c3d75fec` `c6c5f2e4` `3575a4c6` `632c858d` `73b8e2fa` | Five reviews' fixes and probes (rev53a to e) |
| `e675c070` | `wb bench play` |
| `6a9d18e8` | The bench-wasm design; 7 leaves under `5f7rUc`; the probe in `scripts/interp-speed/table-probe/` |
| `6a4a03e4` | Flow checking in hooks; per-case maxes; a ranged value input can be set |
| `c05bc275` | The data legs' hooks lower (closure unions in data, typed-name values) |
| `a45e9976` | Build keys; the stage 4 design (8 leaves under `s1wyR6`) |
| `6a33636c` `190456c5` `2575a12c` | Seams; the timeline and per-step value defaults; rebuilds and the driver |
| `c70762d9` | JS fast suite back under budget; `scripts/suite-times/` |
| `62b55cc7` `22d3e7e8` `5dc1db44` | bench-lir; bench-wasm; heap-free lowering |


## Reviews and tests

- **Reviewed this session:** 67323f2e, 0ec701c0 (session 52's), and this session's play, keys, seams, timeline, checker, data-legs lowering and bench-lir.
- **Not independently reviewed:** `2575a12c`, `5dc1db44`, `22d3e7e8` (see Next 1).
- **Suite times:** the Rust suite ran 33 to 66 s in the hook while agents built; quiet it was about 25 s at the start of the session, before about 150 new wb-run tests and three new crates. Measure it quiet next session. JS: about 29 s under load, per bud53.
  > **Corrected at wrap-up:** the handoff commit's hook, with no agent running, measured `npm test` at **43 s** (cargo 34 s). So the JS suite is over budget again, or bud53's figure was low. Measure with `node scripts/suite-times/suite-times.js` first thing next session. The prime suspects are the new node test under `crates/bench-wasm/tests/wasm/` and the larger Rust build the hook runs alongside it.
- **Prerelease at wrap-up** (`npm run test:prerelease` on `5dc1db44`, 2 min 48 s): JS 483 of 483 passed; every Rust binary passed but one. That one was seam53's frames-pending test, ignored with a non-`red_probe_` name, so the prerelease run ran it and it failed as intended. It is renamed `red_probe_kit_seams_frame_cases` in the handoff commit, and the rest of that binary passes.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`.
- **Stale worktrees:** the 15 from earlier sessions remain under `.claude/worktrees/`. This session's worktrees are all removed.
