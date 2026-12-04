# Handoff: session 45 (2026-12-04)

Start with `job orient`, then this doc. It is current only if nothing has been committed after the commit that adds it. Ben asked for Sonnet implementers and reviewers; blind legs stay Sonnet plus Haiku; Opus for design and open-ended discovery.

## Next

1. **Ben decides `2dW008`** (widened this session): Bench's own core IR (the lowering spike) and, with it, whether Bench's compiler and runtime become **one Rust crate compiled to one wasm module behind a thin JS layer** (the Rust/wasm spike recommends it: [findings](2026-12-04-rust-wasm-spike-findings.md)). Ben said he loves the single wasm block and agreed the pattern is "wasm packages everything, a thin wrapper for DOM/web". He has not yet ruled on the order (new Bench pipeline first, no port of the existing kit).
2. **The two JS hot spots** under `Gu9g76` (filed this session; they do not wait on Ben): the render check rebuilds the workbench once per view send value (82 to 86% of grotesk's load, a 370 to 440 ms hold per commit), and kit/define reads a stack trace per builder call (half of each rebuild; `wb`'s `data:` URLs make it ~18x worse). [The profile](2026-12-04-frame-profile.md) names the files and lines.
3. **Bench stage 1 (`8DjqPl`) is paused at the checker** until Ben rules on 1: if the compiler moves to Rust, the JS checker becomes the parity reference rather than the product, which changes how much of it to build. The checker's first half (`1dS6eW`) was started by an agent and stopped at Ben's pause: its partial, unreviewed work is in `.claude/worktrees/agent-abfcac391eb93463e` (`kit/bench/check-*.js`, untracked). Resume it or discard it once the language question is settled.
4. **Independent review**: the parser (`c474e113`, about 2,900 lines) landed with the integrator's read of its core files only (tree types, expression parser). Review it with the checker, per review.md.

## What landed (all on `main`)

- **modules7 and the rerun** (`feef6f0a`, `f7218a89`): round 9 made the core a prelude (Ben's ruling) and allowed `use "<package>"` with no braces. Fresh legs: difficulty 3 and 4 (from 4 and 5), no guess at a clash, Sonnet exported its own `sum` and `min`. **The modules probe series stopped**; its last edge-rule table goes to the stage 2 spec. [Findings](2026-12-04-bench-round6-and-modules-probe-round3-findings.md), last section.
- **The design doc folded** (`c913b28e`): the body shows the current forms; one status note replaces four revision blocks. `5bzbgD` closed.
- **Stage 1 planned** ([plan](2026-12-04-bench-stage1-plan.md), imported as `8DjqPl`).
- **The lowering spike** (`d0968ce0`, [doc](2026-12-04-bench-lowering-spike.md)): kit/ir's nodes mean JavaScript (undefined on index, lists as references, identity `==`, wrapping stores), so Bench needs its own core IR. Plan and design corrected in place.
- **The spec** (`2b65aec8`): `kit/bench/LANGUAGE.md`, round 9 with a stable id per rule, ~25 `[settle.*]` gaps from the draft's intent and 34 `[decide.*]` main-thread rulings (precedence table, the core as an overloaded built-in table, failing lambdas through its higher-order functions as round 5 showed, no nested optionals, `capacity` and `negative-exponent` traps, SameValueZero keys, two-phase inference, a pinned merge sort). Fidelity script: every round 9 sentence kept apart from marked edits.
- **The parser** (`c474e113`): `kit/bench` lexer and parser, codes E001 to E021, 135 tests, corpus test over the trial legs (round 6 and 7 clean). Its own choices are in LANGUAGE.md as `[settle.parser-choices]`.
- **The Rust/wasm spike** (`cc0ba341`, `83311247`, `4c3d6992`): tracer bit-exact and 1.4 to 1.9x faster in wasm; parser identical but 3x slower end to end when its tree crosses back as JSON; artifact loads wasm all three ways (Ben checked); frame profile as above. Code in `spike/rust/`, kept until the decision.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Stop the modules probes after round 7 | a modules8 draft and another run | if the stage 2 spec finds a rule with two plausible answers |
| Failing lambdas pass through the core's higher-order functions (the draft's meaning) | refuse them (the spec agent's recommendation) | if failure polymorphism in built-ins proves confusing in the blind leg |
| The core as a built-in table overloaded by first-argument type | split names per type | if a user-visible overload rule is wanted |
| Recommend new Bench code in Rust/wasm, no port of the existing kit | port everything now; stay in JS | port: if the core dominated time (it is 1 to 17%); JS: if the boundary can't stay coarse or size is prohibitive |
| J removed from the free code letters (kit/define reserves it) | | |

## Reviews and tests

- **Reviews:** none independent this session. The parser is due one (Next 4). Spec, spike code and docs were read by the integrator at each squash.
- **Fast suite:** passed in every commit's hook; 28 to 33 s, at or over the 30 s budget (`MtAuiy`).
- **`npm run test:prerelease` at wrap-up:** 68 tests, 68 pass, 0 fail (80 s).

## Open

- From session 44, unchanged: `7D8NGV`, `liDGLz`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`; artifacts not republished.
- **Stale worktrees:** 16 under `.claude/worktrees/` from earlier sessions plus the stopped checker's (keep that one until Next 3 is settled).
- The wasm check artifact (private): https://claude.ai/artifact/18GhicK7nRG49qYvLMTnAz
