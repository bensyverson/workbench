# Handoff: the Lens Bench leg passes, CPU tier stage 1, and "the view is the web"

*2026-11-29, end of session 11. Picks up after [the 11-28 handoff](2026-11-28-handoff-page-review-and-tap.md). This session's commits are `c6219b1..` HEAD. Ben was present all session.*

## Needs Ben's eyes

1. **The view-is-the-web draft (`jb69Yh`) is next, and Ben asked whether Fable should write it.** The integrator recommended yes (the most consequential design call since M4; it wants a read not anchored on this session), with the caveats that an Opus integrator then reviews a stronger author's work (fine for a design doc Ben reviews) and that the dogfood legs stay Sonnet and Haiku. Brief it with Ben's ruling, the inventory and his device note, and tell it that the options-1 outline in the plan is input, not a spec. Not yet answered.
2. **Waiting on Ben's rulings** (from [the Lens findings](2026-11-29-lens-bench-leg-findings.md)): state across a Grip rebuild (Event-fed state resets when a drag rebuilds; carry it, or steer such values to params?); a data file a Grammar check can read; a Control's starting value from the Program; hold CPU tier stages 2–4 (the integrator recommends holding them until a workbench needs them).
3. **One easily reversed call to look at:** a vector is now assignable to a read-only list of its components everywhere in kit/ir, not only as a Draw point (`5e0de5a`, 0AGJwU).

## What happened

1. **The 11-28 range was reviewed** (reviewer-ledger-87): nothing serious, four lows. Three fixed in `a40e44f`: float times are monotone (`kit/run/seconds.js`; a float near a fraction with a denominator past 1000 now goes to the microsecond grid), the dev server refuses links out of the root and redirects a slashless folder, the page's H012 message and Commit type. The fourth (`FnTklu`) was accepted and documented in kit/run's README.
2. **CPU tier stage 1 was planned, built and reviewed** ([the plan](2026-11-29-cpu-tier-stage-1-plan.md), `9ebb823`, `2dbcc54`): a slot's `tier: "cpu"`, the needs loop, recursion and heap, L019, L020, D035, N015, budgets counted identically in interp and emitted JS, Knuth–Plass's `breakLines` in a Page Layout test Dialect. The review (reviewer-tier1-92, who fixed what it found under the new ruling) found a HIGH: the loop narrowing missed aliases, so a read typed present was undefined at run time; fixed with a type-based `mayShorten` and one rule shared by lowering and the verifier. Its algorithm-only dogfood (`uogd7b`) was canceled by Ben's ruling below.
3. **A Fable drift review** ([the drift review](2026-11-29-drift-review.md)): no HIGH, five MEDIUM. Ben's rulings are recorded there: the sketches are a generality and composition test set, not a build list; test something small and working before building every piece; a reviewer fixes what is fast to fix (now a local ruling in AGENTS.md's head, overriding review.md until the shared rules change); the delivery flow waits for the core (backlog).
4. **The Lens Bench leg** ([the plan](2026-11-29-lens-bench-leg-plan.md), [the findings](2026-11-29-lens-bench-leg-findings.md), harness in scripts/lens-trial, `b17aadf`): two blind legs, Sonnet and Haiku, each built a whole Lens Bench from Ben's sketch and met his bar (Double Gauss and Sonnar from the 1930 and 1935 Zeiss patents, EFL and BFL right to the third decimal, a Grip that writes a radius back, field and aperture Controls) with **no massage**. Sonnet 234 s and $1.16; Haiku 539 s and $0.71. The trace was trusted runtime JS; no Runtime Lambda carried the optics.
5. **Two founding-example overfits surfaced in the page** (one 8-unit font from the DMG HUD; a stage canvas at one unit per pixel, upscaled pixelated), and Ben ruled: **the view is the web** (recorded in [the delivery decisions](2026-11-23-delivery-decisions.md) and [the plan](2026-11-29-view-is-the-web-plan.md), job `uskwCu`). Any host is web-based; the kit owns the run, the checks and the workbench, not the view; delete what the web already does; take care at the seams between the IR and WebGPU, WebGL, Canvas, JS numbers and strings, Web Audio and Web MIDI. Ben then asked about device screens (DMG, a fixed-resolution e-ink device): his question and the integrator's proposal (a device is a package whose pure part computes a native framebuffer and reports limits as stamped run-time records; the kit gives only a framebuffer seam, stamped diagnostics and a crisp framebuffer view; kit/draw's profiles retire into a Game Boy device package) are a note on `jb69Yh`.
6. **The view inventory** (`8369392`, [the doc](2026-11-29-view-inventory.md)): about 9,100 lines classified; a custom element stage already exists and is most of the protocol; the DMG overfits sit in the stage; `runAction`, `layoutOf` and four tile components are built but not wired; write-back's call sites come from parsing the engine's stack, a seam.
7. **The Lens leg's four issues and the hi-res stage** (`5e0de5a`): WebKit's tail calls dropped a chain's last frame (the H011 in every Lens screenshot; not related to Ben's "1 badged" report); an argument override now meets the slot's check; a vec2 is a Draw point; the stale Ref id block is marked; the stage is backed at CSS size times devicePixelRatio, pixelated only for the Game Boy profile.
8. **Other records:** Book is renamed Page Layout (Ben); aspheres for the Lens Bench are in the backlog, with Ben's question about the GPU answered there (yes: fixed Newton steps per ray, f32, refine in f64).

## Decisions made by the integrator

- The dogfood of stage 1 paired the breaker with a stage-1-only algorithm (then superseded by Ben's whole-workbench ruling).
- `FnTklu` accepted rather than dry-running a build in the scan.
- The general vector-to-list rule (above).
- The tail-call site heuristic is accepted as a stopgap: it fails closed (write-back refuses when it cannot resolve), and the draft should replace stack-parsing call sites as part of the write-back seam.

## Review

- **Reviewed:** `4c6b802..31ea4ff` (reviewer-ledger-87); `9ebb823` (reviewer-tier1-92, fixes in `2dbcc54`).
- **Unreviewed:** `5e0de5a` (the Lens fixes and the stage scale: the tail-call heuristic in kit/define/site.js and kit/page/writeback.js is the subtle part), `b17aadf` (the lens-trial harness, scripts only), `a40e44f`'s `seconds.js` was written by the fixer after review and is unreviewed too. Review `5e0de5a` and `a40e44f` first.

## Prerelease

`npm run test:prerelease` at `5e0de5a`: 19 tests, 19 pass, 37 s. Planted faults unchanged: JS 24/26, GLSL 21/24, the same five escapes. The fast suite is 3,495 tests in about 12 s; AGENTS.md's figure is updated.

## Open

- Issues under `tq0SrZ`: `6GxilM` (Bench refusals name a tier the Dialect may lack: wording, a decision), `9PZnsI` (the verifier accepts a local read typed as an optional's inner type; nested re-lowering may be 2^k).
- `wCaxl0` (CPU tier: revise the design and rule on a read that traps) waits; its dogfood was canceled.
- The lens-trial worktree `agent-a325af0ac1ece9c1f` was locked by its agent's process at integration; remove it with `git worktree remove -f -f` and delete its branch if it is still there.

## Next

1. Ben's answer on Fable, then the draft `jb69Yh` (inputs: the plan, the inventory, the device note on the leaf).
2. Review `5e0de5a` and `a40e44f`.
3. Ben's rulings on the Lens findings' open items.
4. After the draft: its dogfood (`AQdd7m`): the Lens leg again with a web view, and a leg of another medium.
