# Handoff: session 46 (2026-12-04)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Ben asked for Sonnet implementers and reviewers, with Opus for design and discovery only.

**The project changed direction this session.** Ben ruled **one Rust core**: everything moves into one Rust codebase, built as one wasm module for the page and one native `wb` CLI, behind a thin JS layer. The JS DSL and the JS kit retire rather than being ported. See [delivery decisions](2026-11-23-delivery-decisions.md), *One Rust core*. The plan is [the Rust core migration plan](2026-12-04-rust-core-migration-plan.md), imported as root tree **`Osq4lu`**. The old Bench stage 1 leaves are canceled, each naming its Rust successor.

## Next

1. **`92V5IG` bench-check: flow.** Narrowing, definite assignment, all-paths-return, `inout` overlap, must-mark. Its notes carry two seams: the type half's `narrow_uses`, `late_init`, `CallInfo::fails` and the lambda captures; and a done fix-it note. Read `crates/bench-check/README.md` first.
2. **`nyE9h1` bench-eval**, then **`u4I3xT` ports-eval** and **`gJ6zjb`** (the blind leg against the real checker). The ports-eval leaf has a note: hold the ports to Bench math exactly, and to the JS originals within 1 ulp wherever those call `Math`.
3. **`96pzxU` the first page slice**, once the interpreter runs. Its notes carry the editor findings:
   - find the 38 ms worker trip on 10,000 lines;
   - send spans for the visible window only;
   - have `parse` return its tokens;
   - clear history when a document is replaced;
   - run the Japanese IME check, which Ben does at the machine, not over VNC.
4. **`ir-design`** can start once flow lands. It is an Opus design pass.

## Ben's rulings this session (all in the delivery decisions or LANGUAGE.md)

- **One Rust core.** The JS DSL and kit retire. The stack ruling is marked superseded in place.
- **Views are Bench functions returning typed nodes**, which the core diffs into DOM patches.
- **The in-page agent keeps one tool, and its input is a Bench snippet** calling the `wb` verbs as functions. This reverses lab-api §6's JS eval, which is marked in place.
- **Examples:** the plan's order is approved. `strings-parser-sonnet-r2`, `strings-layout-sonnet` and `glue` are dropped.
- **`[decide.too-big]`:** a tree is never more than 150 levels deep. Past that, E021 says to break the expression up, as Swift does. This is implemented in both parsers.
- **Fix-its:** every refusal with an obvious fix carries an edit, tested by applying it (`[decide.fix-its]`).

## What landed (all on `main`)

| Commit | What |
|---|---|
| `846f1c13`, `73586db8` | The ruling recorded; the migration plan imported as `Osq4lu`; the JS hot spots parked in [backlog](backlog.md) |
| `640a7791` | Cargo workspace, `wb-base`, and the Rust gate in the pre-commit hook. Prerelease runs ignored Rust tests too |
| `0a0db85c` | `bench-math`: canonical fdlibm, no fused multiply-add. It matches a `-ffp-contract=off` build of V8's ieee754.cc on all 55,699 cases, native and wasm. V8 itself is only a 1-ulp cross-check, since its bits differ by CPU and its `pow` is the platform's |
| `8b8a37ab`, `fb748fb9`, `5e8bcf8f` | `bench-syntax`, the Rust parser. It matches the JS parser on parity goldens, was reviewed, has the else-if stack fix, and now caps tree depth at 150 with strings never spanning lines |
| `33d3c756`, `ebbaab77`, `26a7c031`, `533b1c8f` | `bench-check`, the type half. It was reviewed, eight soundness holes were fixed, and twelve rulings were made and implemented (A044 to A047 among them). It has 709 tests, and 162 of the spec's 227 rule ids are tested |
| `849accca`, `c5528c8c` | Worker spike: a blob-URL Worker fed the wasm bytes works in the artifact and from `file://`. A round trip costs 0.03 to 0.05 ms ([findings](2026-12-04-worker-spike-findings.md)) |
| `4f0ce369`, `b123089d` | Editor spike: a DOM textarea over a wasm text model. Ben ran it and judged it good; a key takes 3 ms on optics ([findings](2026-12-04-editor-spike-findings.md)) |

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| The toolchain policy leaf: zero crates, the Rust gate, 30 s of warm test time, and 1 MB gzipped for the core | waiting for Ben | if Ben wants a crate or another budget |
| Bench math is fdlibm with no contraction, checked against a clang `-ffp-contract=off` oracle | match Apple-silicon V8 with fused multiply-add | never for determinism; JS parity retires |
| The JS hot spots are parked, not fixed | fixing them in code that retires | if the JS gallery stays in daily use for long |
| Twelve checker rulings, among them refusing polymorphic recursion, `v * 2` accepted, `reduce` literals settling from the lambda, and non-call statements refused | the alternatives in the review | if a blind leg trips on one |
| A list element is not a narrowing place (the spec's literal reading) | allowing `if xs[0] != none { xs[0] }` | if legs keep reaching for it |

## Reviews and tests

- **Reviewed independently:** wb-base and bench-syntax (one high finding, fixed), and bench-check (twelve findings, all fixed or ruled).
- **Not yet reviewed:**
  - `533b1c8f`, the checker follow-ups, about 950 lines;
  - `5e8bcf8f`, the depth cap, which reworked how the parser counts depth in both parsers.

  Review them with flow, at the next trigger.
- `bench-math` was checked against an independent oracle, not by a reviewer.
- **Fast suite:** green on every commit. The JS half runs about 25 s, and the Rust tests about 7 s, with 3 s to build.
- **`npm run test:prerelease` at wrap-up:** JS 68 of 68 pass (81 s), and all ignored Rust tests pass.

## Open

- **From session 45, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`. `liDGLz` is answered by the views ruling and can close once the views leaf lands.
- **Check pages (private):**
  - wasm https://claude.ai/artifact/18GhicK7nRG49qYvLMTnAz
  - worker https://claude.ai/artifact/Qq3ZtWmFbL4iW2UtWZpvjw
  - editor https://claude.ai/artifact/VKBnYyHHkErEEDzg8diVqc
- **Stale worktrees:** 16 under `.claude/worktrees/` from earlier sessions. This session's worktrees were all removed, and the quarry checker worktree is deleted too.
