# Handoff, session 110 (2026-12-17)

Commits `0ecc5c09`..`82a4ee43` (`git log 0db07d1d..`), all pushed. Prerelease: `npm run test:prerelease` passed at wrap-up on `82a4ee43` (js 700 s, rust 534 s, doc 26 s, exit 0; wall times are inflated by other work on the machine).

## Landed

- **Ladder phase 1 ran** (`GpeOCG`, [findings](2026-12-17-ambition-ladder-phase-1-findings.md)): rungs 1 and 2 as eight blind legs (Sonnet x2, Haiku, Qwen on each rung). Rung 2 passes for all four models; rung 1 splits on whether a package exports a point query (one Sonnet leg fails 1.3) and on Qwen's coarse volumes (fails 1.2 narrowly). Wall: Sonnet 6 to 11 min, Haiku 11 to 14, Qwen 51 (rung 2) and 84 (rung 1). Carry candidate: r1a Sonnet, runner-up Haiku.
- **Decisions made for Ben (he was away)**: the rung 2 text format and the spot-radius rule accepted; a leg names a glass by its catalog name in `glasses.csv`; `adapter.sh run <leg>` automates the adapter. Ben's question on the glass data's licensing: the data now comes from refractiveindex.info (CC0), names kept as nominative use; the six-digit code is the fallback if Ben wants zero trademark risk.
- **`glasses.csv` replaced from the CC0 database** (`5aef665f`): coefficients all matched; two codes and three densities moved; N-SF8's Vd 31.31 was right.
- **Harness fixes**: `legText` plays on a Program whose text fills in over its first steps (`8adef159`); `audit.js` false contamination marks (`4390fcc7`); `adapter.sh run` writes its own sandbox profile.
- **Qwen implementation runs** (ledger, all judged): loan explorer residue snap (`7c990f39`, pass, a clean hunt), the two macOS check false negatives (`ed845dba`, pass), stores into a list item on the GPU (`6a15038a`, pass on the build, then **dual review plus a browser parity run**). The two reviews (Sonnet, Qwen) found nothing; the browser parity run found that `needs.rs`'s trap gate (what `wb bench check` reads) did not read the new proof, so a program that lowered was refused by the check. Fixed with a regression test through `needs_with_all_traps`. Leaves `gYb5Fq`, `coY4Fa`, `t3KDa4`, `SVlz5M`, `sfKJNR`, `GpeOCG` closed.

## Next

1. **The carry and phase 2** (rungs A, 3, 4; design section 8): copy r1a Sonnet's `packages/cad` forward (`tasks/<task>.carry`), write the `motion`, `lens3d` and `tracer` task files and given files (none exist), run. Rung 4's leg adds the ray query itself (design D7).
2. A Sonnet leg's **picture read** was only of `shot.png`; read each part's own views if a rung depends on them.
3. Open from before: `GfzvOP` (a Program's display, a decision), `UJIVsO` (audio), `VvGb5n` (the slow prerelease suite; needs a quiet machine), `YT6JyQ` (f32 against f64 through a Sonnar-like stack, can start now that rung 2's lens data exists), the leaf for the device's real `MAX_FRAGMENT_UNIFORM_VECTORS`.
4. Small, from the loan hunt: `data-desk`'s `total()` tested against `== 0.0` and `page-layout`'s `pen.y` are the same species as the loan bug (listed in the Qwen report, not fixed, not filed).

## Ben's eyes

- The glass names and data source (above); the carry choice; whether Qwen's rung 1 and 2 results (correct but slow, weak pictures) change how many Qwen legs the later rungs get.

## Qwen (trial report)

Eight runs this session. **Strong**: a hunt that found the cause with confirmed predictions (loan), a settled fix with red tests from saved shots (checks), and a kit change from a tight brief that found its own emitter bug and corrected the brief's index rule (GPU stores). **Weak**: it missed that the check path needs the proof too; its review declared 41 cells held through a lowering-only harness, as the other reviewer did. **Blind legs**: correct where an oracle checks, 5 to 8 times slower than Sonnet, rougher pictures, and no `REPORT.md` on the rung 1 leg. Briefs that worked again: "prediction before each probe", "if the premise is false change nothing", a probe matrix with "do not count the author's tests". New: a review brief should name the user-facing path (`wb bench check`, a browser picture), not only the lowering.

## Traps

- **A reviewer or author tests only the lowering gate** → a change that lowers can still be refused by `wb bench check` (`needs.rs`); put one test through `needs_with_all_traps` and one real-GPU parity run on any new lowered form. (confirmed 2026-12-17)
- **`ladder/audit.js` flagged a relative `examples/` or `..` path** → the guide teaches `examples/<preset>.bench` in a manifest and a leg may `cd`; only a founding example's name or an existing path outside the leg counts. (confirmed 2026-12-17)
- **An adapter run on a leg whose package is a symlink or under `model/`** → the copy is empty; put a real `packages/` in the leg first. (confirmed 2026-12-17)

## Addendum: phase 2 and the extension experiments (same session, later)

- **Ladder phase 2 ran** (`D9ZKG4`, [findings](2026-12-17-ambition-ladder-phase-2-findings.md)): the rung A (motion), 3 (lens in 3D) and 4 (tracer) harness (task, oracle, checks, smoke, tests; `df935031` and the commits before it) and nine blind legs, all audited clean. Rung 3 passes for Sonnet and Haiku (9/9), Qwen 7/10; rung 4: Sonnet and Haiku 6/6 (Haiku's furnace passed on a flat white picture, now flagged), Qwen 4/6 (no CPU path); rung A: A.2 failed for everyone until `tasks/motion.md` said what the package is for (Ben's ruling); the rerun in `2026-12-17-ra2` passes for Sonnet and Haiku, Qwen still fails A.2.
- **Package extension** ([note](2026-12-17-package-extension-dream-code.md)): agents' default for extending an imported package is an in-place edit; a query can compose from outside (Qwen, 432 lines), a new shape or step cannot (`Step` is closed). The recommendation (not a ruling): packages are freely writable by default; open union or shape registry is the first candidate seam.
- **License leaf `uU1Bpx`** filed (origin, license and notices for imported packages, the hash friction K006). Ben's call open: the strong-copyleft default (recommended: refuse with an override).
- Harness fixes: the furnace's saturation note; `audit.js` ignores Claude Code's own tool-result spill; `setup.sh` `.carry` skips `#` lines; `adapter.sh` serves cad, motion and lens3d.

## Next, updated

1. Rung 4b (tracer as a Mac app) and rung 6 task files do not exist; rung 4's GPU against CPU (4.4) and scene 2 of the furnace need the main thread on the Mac GPU; the nine legs' pictures are unread.
2. A language-design call for Ben: an open `Step` union or a shape registry; a visibility between `pub` and `export`; a root solver and `acos`, `asin`, `cbrt` in the math library (every torus leg wrote them).
3. `uU1Bpx` (license), then a Sonnet leg that imports an MIT package, modifies it and bundles.

Prerelease on the phase 2 commits (`npm run test:prerelease`, at wrap-up): passed, exit 0 (js 685 s, rust 515 s, doc 24 s).

## Addendum 2: what landed after the phase 2 addendum

- **Rung 4 reruns:** r4b (gray room), r4c (the "mine to change" clause), r4d (one Opus ceiling probe, `WB_CEILING_PROBE=1`): Opus delivered all scenes (judge 4/4/4, composed with cad P 104), so rung 4's failures in the other legs were capability, not the kit. `check-tracer.js` now reads a leg's PNGs from `out/` and names the gray room as scene 1.
- **Rung 4b and rung 6 harnesses** are in (`tasks/tracer-mac.*`, `tasks/tracer-esp32.*`, carry r4d Opus). Rung 6 ran (r6a: Sonnet 5/5, Haiku 5/5, Qwen 6/6, all audits clean): too easy, no package pressure. Rung 4b has run no leg: it needs a quiet machine (no Qwen) for the speed ratio, and `native.md` does teach `--platform macos`.
- **Leaves filed:** `lWXwh2` (WB002 on a lost WebGL context says "bug in the GPU lowering"; Haiku's tracer page shows it on Ben's machine), `uU1Bpx` license, `D9l1DW` math, `XWLalG` GPU accumulation (design first).
- **Next:** run a rung 4b Sonnet leg with no Qwen running and time `./<app> --headless --fast --frames <n>` against the page; make rung 6 press harder (clear ball or prism, a larger picture) and rerun; decide the license leaf's design note; the GPU accumulation design (Fable-high or Opus). Prerelease was run once earlier today (passed); since then only `scripts/guide-trial` and docs changed (suite 250 of 250).

## Addendum 3 (2026-12-18): GPU textures, math, stage 8 design

Landed and pushed (HEAD `22c4c988` or later): `asin`, `acos`, `cbrt` on every backend (`4e8ef7e8`); the WB002 lost-context fix (`29563860`); GPU textures slice 1, Rust half and page half (`fef5ab44`, `ff29f788`) and slice 2 data textures (`22c4c988`), each with a dual review (Sonnet plus Qwen high) and a fixer taking the union; the design docs `project/2026-12-18-gpu-textures-and-accumulation-design.md` (Ben ruled: take the recommendations; WebGL2; no per-frame GPU-to-CPU readback, readback only on request, asynchronous when a Program needs it) and `project/2026-12-18-network-and-agent-workflows-design.md` (stage 8; **awaiting Ben's ruling**: split into 8a calls out, un-park now, 8b other people, parked; the `tasks:` block in its last section is not imported). Ben's requirement: any network persistence needs a conflict story (backlog, "chapter 2 stage 8"); the artifact `db` and `room` guarantees on concurrent writes are unprobed.

Qwen this stretch (ledger judged, nothing pending): WB002 fix mixed; slice 1 Rust half mixed (strong red probe, two reviews and a fixer needed); slice 2 as one wide brief **fail** (208 reads, zero edits in 60 minutes: for a slice built on landed code, name the files and the pattern to copy, split Rust from page, require the red test early; Sonnet implemented it instead); both review rows pass (Qwen reviews found a unique MED or LOW each time).

Open leaves: slice 3 `5v90L7` (accumulating surfaces) then slice 4 `ApoLVo` (guide and rung 4c); slice 2 follow-ups `icxIE4` (a spilled list through helper functions; a texture size cap); `IcNZkN` (`is_picture` by declaration); `MboBdT` (numeric toolkit design: matrices, quaternions, roots, solves, integrators; Ben wants the 80/20 for graphics and physics papers); `uU1Bpx` (license/origin/notices); `lWXwh2` parts 1 and 3 (a real driver log; a cost warning in `wb gpu`). Rung 4b speed ratio and a harder rung 6 are still open from the ladder.

Prerelease suite (`npm run test:prerelease`) on `22c4c988`: ok, exit 0 (js 743.9 s, rust 576.4 s, doctests 30.7 s; inflated by other work on the machine).

## Addendum 4 (2026-12-18, late): slices 2b, 3, roots

Landed and pushed (HEAD `6de6d12f` plus this note): `7f22fb86` (a spilled list passed whole to a helper as texture + count; `is_picture` recognized by declaration), `546a1ff0` (GPU slice 3: `accumulate` / `accumulateShown` surfaces, `passes`, W020, the page's progressive job; the first version failed `wb bench check` and `wb bundle` on every accumulate surface, found only by the Qwen review) and `6de6d12f` (the `roots` package, rewritten by a Sonnet fixer after two reviews found silent wrong roots; residual check makes "never a non-root" true by construction; `scripts/roots-stress/` is the exact Fractions-and-Sturm reference, run it before changing the package). Prerelease suite on `6de6d12f`: ok, exit 0 (js 725.5 s, rust 553.3 s, doctests 27.9 s). Qwen ledger: nothing pending.

Ben's decisions this stretch: the GPU design recommendations were taken; no per-frame GPU-to-CPU readback (readback only on request, asynchronous if a Program needs it); any network persistence needs a conflict story (backlog); the stage 8 split (8a calls out, 8b other people) still awaits his ruling; the node names `accumulate`/`accumulateShown` (not `surface(..., passes:)`) were accepted by both reviewers and are mine to flag: he may prefer another shape.

Qwen capability picture (ledger notes carry the detail): it finishes pattern-and-pointer work cleanly in minutes (is_picture by declaration; the spill-through-helpers lowering with 7 red-first tests) when the brief names the files, the pattern to copy and asks for the red test early; a wide brief on landed code with no early test made 208 reads and zero edits in 60 minutes (slice 2, fail); its numerics (roots) passed its own tests while four reproduced HIGH defects stood, because the oracle for a mathematical property was built by the Sonnet reviewer. Qwen reviews found unique HIGH/MED findings in every dual review this stretch (the accumulate check/bundle refusal; polish worsening roots; the lost-context `null` log). Always dual-review wire formats, lowering and numerics.

Open leaves (see `job orient`): `lWXwh2` parts 1 and 3; `icxIE4` follow-ups (retyped smaller-max list false R002; a texture size cap; the unused list struct in GLSL); `MboBdT` (numeric toolkit design, roots follow-ups in its notes); `uU1Bpx` (license/origin/notices); the stage 8 tasks block awaiting ruling; ladder rung 4b speed ratio and a harder rung 6; slice 4 `ApoLVo` (guide recipe and rung 4c, now unblocked: accumulation, textures and data captures all exist; its probe is the harness's own check).
