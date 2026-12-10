# Handoff: session 88 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Ben asked how the kit handles a host's CPU, GPU and memory limits. The answer became stage 5, and much of it was built:**
- target profiles: requirements are inferred from the code, and targets are declared as data;
- an ESP32-C3 spike: bench-c's C runs unchanged and bit-exact under QEMU;
- profile limits and the first ESP32 profile (`esp32-c3`), with the region's chunk cut from 64 KiB to 4 KiB;
- the `memory` trap.

**The prerelease suite fell from 918 s to about 144 s idle, 221 s under load.** Four reviewers covered this session's work and last session's unreviewed blob store: three checker bugs were fixed, plus one dedupe bug.

The design is [the target profiles design](2026-12-10-target-profiles-design.md). Ben ordered an **M5Stack CoreS3 Lite** (ESP32-S3) for the S3 profile and the dogfood.

## What landed (265f56c3..HEAD)

| Commit | What |
|---|---|
| 9f6e11d4 | `ALtPsc` target profiles: `full` and `gpu`, `Need::F32`, profile-neutral R codes, R010 for an emulated need, `wb check --target`, the `needs:` line, manifest `targets` (K026); the design doc and stage 5's plan (prof88) |
| 179a2486 | `q2apLE` the ESP32-C3 spike: 39 of 39 programs bit-exact under QEMU, with memory, stack and soft-float costs; scripts/esp32-spike/ (esp88) |
| 588849df | `SSTB3o` profile limits, the `esp32-c3` profile, R011, `bench_lir::footprint`; MIN_CHUNK and CHUNK_BYTES are now one 4 KiB constant (lim88) |
| af80ef3a | Ben's ruling on `ORX1SS` (option a) recorded |
| 1aab8ab3 | `ORX1SS` the `memory` trap with a site: ALLOC_SITE, Stmt::Site, Stmt::Halt (mem88) |
| 8abfd403 | `vBvzoe` the prerelease runner, the `ignored.js` filter, `wb-sweep`, `npm run test:release` (pre88) |
| 8d723041, b3c07d4d, 16a1d297 | review fixes: profile findings deduped across files (rev88b); every way code could write a Blob, plus a lookalike `.file` record (rev88c, review of d23f6d1f); prerelease runner hardening (rev88d); a README overclaim (rev88a) |

**Reviewed:** ALtPsc, SSTB3o, ORX1SS, vBvzoe, and d23f6d1f, which is ksOMyy's first half; that leaf is still open, and its note says its second half needs its own review. The spike's code is disposable and was not reviewed.

## Decisions made this session (for Ben)

1. **Requirements are inferred and targets are declared as data** (Ben agreed). A package may *promise* a target in its manifest, but never declares a need. Passed over: a `requires:` line, for the same reason as the `host` block ruling.
2. **The ESP32 plan:** an ESP32-C3 profile first under Espressif's QEMU, tested in prerelease only; then an S3 profile on the CoreS3 Lite (Ben ordered it). The CoreS3 SE was passed over because it drops the IMU, camera and battery.
3. **The region's chunk is 4 KiB on every engine** (the builder's call, which I took). At 64 KiB every Program needed 131 KB of the C3's 155 KB. The compiled engine shows no cost; the interpreter is 1 to 3% slower on heavy allocation. Passed over: 16 KiB (not measured) and a chunk size per run. Suspected cost: the page core's chunk lookup on heaps over 1 MiB (`cVHMi6`, to measure).
4. **`memory` is a Bench trap with a site** (Ben, option a). The LIR interpreter and C agree on its point; wasmi and V8 agree on its site only. That gap is leaf `ZWGj0K`. bench-eval and the IR interpreter are excused.
5. **The prerelease filter is derived from ignore reasons** (`scripts/rust-tests/ignored.js`). A red probe ignored with its leaf's name never runs in prerelease. Passed over: a name prefix and a hand-kept list.
6. **ALtPsc's open choices, taken as the builder made them:**
   - what a Program runs is `clock`, `init`, `step` and `text` plus their callees (`check` and `describe` run at build time);
   - a manifest promise covers the Programs that use the package's language, not every `pub` function.

## Next, in order

0. **Qwen is on hold** (Ben, 2026-12-10, while he updates it). Send its leaves to Sonnet until he says it's back.
1. **Re-time bench-lir's tests on a quiet machine.** The hook's Rust run went from about 35 s at the session's start to 41 to 63 s, with bench-lir's integration tests the slowest at 40 to 62 s. All of it ran under load averages of 35 to 50 from Ben's model update, so this may be load, or it may be 1aab8ab3's Site statements. Measure with `RUSTC_BOOTSTRAP=1 cargo test -p bench-lir --test it -- -Z unstable-options --report-time` at a low load, against 588849df.
2. **Measure the page core on a large heap since the 4 KiB chunk** (`cVHMi6`).
3. Then last session's queue, minus what this session did:
   - persist `4xbe9f` and Save `w84dDN`;
   - the second half of file in, `ksOMyy` (read its new notes);
   - `7PoNg8`;
   - stage 3: `czgkt5`, then `sc5btn`, then `ezkTAJ`;
   - stage 1's dogfood `fwu9UV`.
4. **Stage 5 waits on stage 4** (`awoeat`, the C export) for the ESP32 platform leaf `GFDgRC`. Its notes list the spike's requirements for the ESP-IDF template. The S3 profile waits on Ben's board.
5. **Issues filed this session:**
   - profiles: `CiYSCD`, `OU29KE`, `yQpEC6`;
   - memory: `G5eJuk`, `h82Ypc`;
   - the blob store: `r14QsO`, `Jg7njg`, `1j3grZ`;
   - a note on `ksOMyy` about matching the browser's picker.

## In flight

Nothing: every agent is integrated, and no worktree or claimed leaf is left.

## Lessons

- **A wait loop over `pgrep -f <pattern>` matches its own command line** (harness.md says so). I wrote one anyway; wait on the background task's notification instead.
- **Ben's model update loaded the machine to 35 to 50,** which made the hook's timings useless for regressions. Check `uptime` before reading a time as a regression.
- **A builder's report of "no cost" may come from small inputs.** The 4 KiB chunk was measured on small heaps, and rev88a raised the large-heap case.
- **Every fresh worktree lacks the wasm-dev artifacts,** and all seven agents rebuilt them. project/README.md says so; keep it in every brief.

## Prerelease

`npm run test:prerelease` at 16a1d297 (the new runner): exit 0 in 220.8 s wall (js 220.5 s, rust 78.5 s, doc 13.1 s), at a load average of about 35 from Ben's model update; idle, the reviewer measured 143.7 s. The dropped-test guard held. `npm run test:release` has not been run end to end; run it once at the next release (about 7 minutes estimated).
