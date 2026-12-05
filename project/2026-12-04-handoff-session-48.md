# Handoff: session 48 (2026-12-04)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Ben asked for Sonnet implementers and reviewers, with Opus for design and discovery only.

**Bench now has a formatter, warnings and a fix verb, a modules spec, a shared runtime (bench-rt) and the IR's types, nodes and verifier (bench-ir).** The page slice is reviewed and hardened, and its caret is fixed (Ben confirmed).

## Next

1. **Review `3dec8944`, bench-ir** (about 3,300 source lines, unreviewed), before lowering builds on it. The as-built choices are in the IR design doc, under "The nodes".
2. **The IR leaves under `T986AZ`**, in order:
   - `5FwEX1` f32 vectors in the checker and bench-eval;
   - `CZiQIA` first-order lowering (its note: whether a map place's `default:` is evaluated lazily must match bench-eval, and wants a decide entry);
   - `2FKOvh` the IR interpreter, **with heap frames, no host recursion**;
   - then `Z2u2WW` and the parity leaf `2Dcv8Q`.
3. **The modules checker `AhbIZw`** is unblocked by `kit/bench/MODULES.md`. Its notes carry:
   - `export` as a stage 2 word;
   - the `name-type` trap (Q1);
   - a coverage test for MODULES.md;
   - three core union rules LANGUAGE.md should state.
4. **`96pzxU`, the page slice, waits on Ben:**
   - try the download button in the artifact (https://claude.ai/artifact/W8Du6bgREgsBTf7DuTQ3jJ; it declares `downloads` now);
   - the `?trace` run on 10,000 lines;
   - the Japanese IME check at the machine.
5. **Two filed findings from the bench-rt review**, each with a `red_probe_` test:
   - `n5GGi6`: a forged length of zero-width items loops; the ruling is a cell budget on the decoder.
   - `dh92at`: `wb_base::json` keeps duplicate keys; the ruling is to refuse them, checking the JS parity goldens first.

## Waiting on Ben

- **The formatter's layout calls,** listed under "Format" in bench-syntax's README. Ben may want to flip some:
  - records and if-expressions that fit collapse to one line;
  - blocks are never one line;
  - binary expressions never break.
- **A warning for the statement form of `match`** where the expression form would do (Ben saw the verbose `landed` in the demo). It is not filed. It would be a new advice entry in LANGUAGE.md first.

## Ben's rulings this session

- **`toF64` accepts `.5` and `1.`** (`[decide.conversions]`); landed after the handoff.
- **Heap frames for the page's engine; wasm compilation later and ahead of time, not real-time** (the migration plan, Artifact delivery). `?trace` on 10,000 lines: 14 / 16 ms event to DOM, under the 37 ms budget.
- **A short one-statement block should stay on one line** (Ben expects it from LoadHigh): filed as `GD3vxW` with a proposed rule to confirm with him before building.
- **The download button works** in the artifact. The `?trace` readout only works from the local file (the viewer drops query strings): `target/page-slice/long10k.html?trace` is a 10,000-line build for it.

- **`pub` shares within a package; `export` shares beyond it** (`[pkg.export]` in MODULES.md; `[lines.pub]` points there). `export` outside a package is refused, with a fix-it to `pub`.
- **The caret and selection look right** after `b90179af`.

## What landed (all on `main`, pushed)

| Commit | What |
|---|---|
| `b90179af` | The caret drift: the highlight layer's `<code>` took the UA's Courier, so each line was 20.4 px. Measured with `sleepy` (headless WebKit) |
| `ec439dc2` | Round 8 finished: the A007 shadowing tip, run checks widened to the tracer (both legs pass), the findings doc, the `toF64` doc fix |
| `61dafb9b` | bench-eval review: a recursive constant under a huge depth budget aborted `wb` |
| `36659239`, `87d3bbd5` | `wb bench format`, and its review's two comment fixes plus fuzzers |
| `9ee1e279`, `08b63ac9` | The page review's hardening, then its five findings: the undo race, a restart cap, CRLF and surrogate sync, frame faults; downloads through the viewer |
| `0a0eac97`, `9dacd4ba` | `kit/bench/MODULES.md`, the modules spec, six decisions after promotion, and the `pub`/`export` ruling |
| `abdfad3f`, `cd4ba61d` | Warnings (W001, W002), typed fix-it applicability, `wb bench fix`, and its review's fixes |
| `7751eda5`, `ddd0eadd` | bench-rt (the shared runtime, the binary and JSON encodings, the Engine trait, the call owning its stack), and its review's three fixes |
| `f42b5554` | Five filed findings: default-place fix-its, package warnings, `try (call)`, the format reparse guard and exit 4, atomic writes, a stale-wasm test message (frame VERSION 3) |
| `3dec8944` | bench-ir: the type table, the nodes in arenas, the printer and a verifier with 25 rules (unreviewed) |

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| The six MODULES.md questions, each with the agent's recommendation:<br>1. A value write traps `name-type`.<br>2. A read by a name is plain only with one declaring field.<br>3. A package exports `export` declarations.<br>4. A range conversion goes through an alias.<br>5. Events past `max` wait for the next step.<br>6. The GPU subset is provisional. | The options listed in MODULES.md's last section | If Ben wants a refusal over a run-time trap (Q1), or `.checked()` for ranges (Q4) |
| `toF64`: a doc fix only (the `Number(s)` row shows the helper) | A new `toNumber`; changing `toF64` | If a third port needs the helper: a shared package |
| W001 offers no fix-it when a call site passes a `default:` place | Always offering it | — |
| `format` exits 4 when it cannot tell (a parse refusal), 1 only for "would change" | 1 for both | — |
| The unsafe `Send` on `Lent` in bench-eval (the main thread read it: the lender joins, nothing is thread-local) | A `Send` value type | If bench-eval ever shares values across threads |
| The native stack is capped at 256 MiB | No cap (a depth of 1e9 reserved 128 TB) | — |
| The size test's recorded wasm moves to 431,544 bytes gzipped | — | Ben's 1 to 2 MB ruling holds |
| Red probes are named `red_probe_*` and skipped by `test:prerelease` | Leaving them ignored, where the prerelease run executes them | — |

## Reviews and tests

- **Reviewed this session:** u5Q7yA (`a2b75d72`), 96pzxU (`4ad099ee`), 6h14OX, iqP7bZ, ucnilJ, 9AFXVg, u4m8j7, R605Bj. **Not reviewed:** `3dec8944` (bench-ir), and the fix commits `08b63ac9` and `f42b5554`; each was read in full by the main thread.
- **Fast suite:** green on every commit. JS has about 6,340 tests and takes about 30 s, over budget under agent load. Rust has about 1,500 tests.
- **Prerelease at wrap-up:** JS passed 68 of 68 (76 s). The Rust prerelease first failed on the bench-rt review's two red probes, because `--ignored` runs every ignored test and cargo stopped at that binary. After the `red_probe_` rename and `--skip`, the Rust half passed 12 of 12.

## Open

- **From session 46 and 47, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`.
- **The pre-commit hook doesn't build the release wasm.** The web boot tests now say "the release wasm is stale" when it predates an ABI change. Rebuild it with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`.
- **Stale worktrees:** the 15 from earlier sessions remain under `.claude/worktrees/`. This session's are all removed.
