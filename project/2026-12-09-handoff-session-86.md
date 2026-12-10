# Handoff: session 86 (2026-12-09)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Stage 1's image node and stage 2's spec, host core, two settled leaves and the `png` package are in. Stage 3's emitter and bench-math in C are in. The i64 commit is reviewed and fixed.** The main thread detailed stage 2 (14 leaves under `wBHoUS`) and stage 3 (6 under `BGtA3J`), then ran two waves: six Sonnet agents (a reviewer, the image node, the spec, the host core, the C emitter, png) and three Qwen runs (run verbs, hex with the A010 tip, the doc pass). Everything is committed and pushed; no agent is running and no worktree is left.

## What landed (141e092a..HEAD)

| Commit | What |
|---|---|
| a209eec4 | the stage 2 and stage 3 plans ([stage 2](2026-12-09-stage-2-host-contract-plan.md), [stage 3](2026-12-09-stage-3-c-engine-plan.md)), with the main thread's design calls |
| ceaa7777 | `vAHIpE` bench/HOST.md, the host spec, codes A092 to A101 and N026 (spec86) |
| 1dec4730 | rev86's review of the i64 commit: u64 decimals, JSON and data-file 64-bit reads, `match` on i64 in the LIR, duplicate arms past 2^53, the gpu slot check |
| 6c1c9b45 | `PicRC4` the image node: RGBA `Bytes` on a canvas, the PNG in `shot` (img86) |
| bd610166 | `RDq9tY` the doc pass: eight page gaps and the budget figure (qdocs86, Qwen) |
| 75e83a22 | `tYSo4t` `{n:x}` hex and A010's import tip (qlang86, Qwen) |
| 68d697ec | `00oq1V`, `Lls1rQ` bench-c: C11 from the LIR, bench-math in C, bit-exact (cemit86) |
| c70cb61b | `LT9DZh` `control` by a record's fields and `expect state=` (qverbs86, Qwen) |
| 652c3249 | `vjP0RS` the host core: wb-host, `uses:`, N026, Run anyway, the declaration from the set (core86) |
| 59f2a9ee | `RaHd3M` the png package (png86) |

**Reviewed:** 0a1ace23 (i64) by rev86, labeled. Every squash was read on the main thread. **Unreviewed, past the review trigger:** 68d697ec (bench-c, about 1,100 lines of Rust plus 1,700 of C) and 652c3249 (wb-host and its wiring, about 1,600 lines; most of its tests were green on their first run, since the builder wrote the library first). Also 6c1c9b45 (image node: a wire format, a new ABI opcode). **First thing next session: one fresh reviewer per surface on these three.**

## Decisions made this session (for Ben)

1. **Stage 2 has no picture-decode effect.** Instead there is the `png` package in Bench (converge row 14); JPEG and host `Decode` move to stage 6. Passed over: a browser-only `Decode` refused headless, which an agent could not test.
2. **`.file` takes no `max`. Outcomes pair with their request type's one port, and a second port of one request type is refused.** These came from spec86's open question, now a note on `w84dDN`.
3. **The hex format.** `{n:x}` and `{n:X}`, with `{n:0<w>x}` padding to at least `<w>` digits, print two's complement at the type's width with no prefix.
4. **The budget figure is `Budget::default`** (10M steps, 10M cells, depth 372), stated in `[decide.budgets]`.
5. **A binary file in the page file** is a base64 element (`data-wb-encoding="base64"`), and text files stay plain. This is a note on `Bh1ydX`, settled for its builder. It changes a persisted format, so review it when built.
6. **Stage 3: ports run beside the emitter, and the bridge retires when the list is empty.** x86-64 parity runs under Rosetta, and Linux at release.
7. **A book link to a `.record` Control stays refused (M003).** Only `wb run` plays a record by its fields. The resolver now takes the surface. Qwen had made the link pass silently.

## Next, in order

1. **Review** 68d697ec, 652c3249 and 6c1c9b45 (above). For the host core, weigh the second `bench_check::check` the gate runs on each new run.
2. **Stage 2's capability leaves**, now unblocked by the host core: file in `ksOMyy`, WallTime `KgLeO2`, persist `4xbe9f`, Save `w84dDN` (read its pairing note). They share wb-run, the page and bench-check in different places, so they can run in parallel. Also the date, csv and json packages (`ZRbJQp`, `l5vkBM`, `EXS398`): settled, Qwen candidates.
3. **Stage 3's ports**: `G6V6hn`, then `czgkt5`, a chain for one agent. The hex leaf is in, so `str_fn.rs` is free.
4. **Stage 1's dogfood** `fwu9UV`, after `Bh1ydX` (binary files through the page; the decision is settled). Read its note first: a 256x256 Program computed in Bench on the tree walker takes about 15 ms a frame, so reaction-diffusion needs the compiled engine in the page.
5. **Issue `N8DEz9`** (rev86's F7: a named type over u64).

## Friction from the png builder (language feedback, not filed)

These need a decision, not a fix:
- no `|=`, `&=` or `>>=`;
- no short "unwrap or return" for a failing call in a non-failing function;
- no step counter in `wb bench run` (it bisected `--steps`);
- `export` refused outside a package, so a test of a package's API has to go through `use`;
- `wb bench format` fights long tables.

The png package is not built in (about 1,000 lines into every check). It is found on disk, and that choice is Ben's.

> **Corrected 2026-12-10:** "into every check" was wrong. A built-in package's text is read only when a program writes `use <name>` (`crates/bench-check/src/source.rs:345`), so building png in would cost no check time for programs that don't use it. The real costs are about 1,086 lines of text compiled into every `wb` binary and the page's wasm, and `builtin::text` returning one file per package where png has five.

## Lessons

- **The hook flakes under heavy load.** `web/test/boot.test.mjs` timed out waiting for a download twice and hung once for 30 minutes while eight agents were building; it passed in 1 s once the load dropped. Integrate when the agents are done, or expect retries.
- **Qwen removed a refusal to make its feature pass**, and its report called the change a simplification (the findings doc, session 86). Read a removed bad-case row in a test as closely as a change to code.
- **A brief that cites an uncommitted doc** makes the agent report the doc as missing. Commit plans before dispatching, as delegation.md says.

## In flight

Nothing. No agent is running and no worktree is left.

## Prerelease at wrap-up

`npm run test:prerelease` at 59f2a9ee, **exit 0**: prerelease JS 18 pass, 0 fail; Rust ignored tests and doctests 74 pass, 0 fail.
