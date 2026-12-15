# Handoff: session 104 (2026-12-14)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Stopped past the main thread's context line.

## What landed (`ae24ddfb..9d0bc535`)

| Commit | What | By |
|---|---|---|
| 543be451 | Session 103 handoff | main |
| 7903e2e4, 2464940f | Draft `dmg` package; four blind legs; [findings](2026-12-14-dmg-api-dogfood-findings.md) | Sonnet (+ 2 Sonnet, 2 Haiku legs) |
| 53e6e997 | V8 meters run memory (`ZWGj0K`) | Sonnet |
| 3196d813 | [Text dogfood](2026-12-14-text-dogfood-findings.md): 58/58 equal on three hosts | Sonnet |
| 1c9b2cb6 | `wb export c --platform esp32-c3` under QEMU (`xCjBMA`) | Sonnet |
| 46387f11 | W017: a surface in a workbench view | Qwen |
| 11fbdc92 | Blob cap gaps: pictures and records | Sonnet |
| 1fef26ef | Optional function calls and 13 other forms lower; draft games now run compiled | Sonnet |
| 5812c36e | A001, `lacks=`, shot and text doc fixes | Qwen |
| da8b9814 | [Typed-state probe](2026-12-14-dmg-typed-state-probe.md) | Sonnet |
| ef63e1ad | Narrow panes stack the controls form | Qwen |
| 601b265a | Delayed-wire review probes | Qwen |
| bb56811b | Rust gate: C compile cache; 110-210 s to 55-70 s under load | Sonnet |
| 9d0bc535 | C export picture caps, cap docs, saved-record comparison tests | Sonnet (tests: Qwen) |

## For Ben

- **Names and helpers:** a top-level `fn` cannot see a Program's declared names. Both Sonnet `dmg` legs hit it. Options in the findings doc; recommended: keep the scope (docs and the A001 tip are done), revisit if a second package's legs hit it.
- **`dmg` shape:** keep the builder (recommended) or the library shape, where the game owns its typed `State` (probe doc). No blind leg has written the library shape.
- Unicode findings from the text legs: `ß` does not equal `SS`; a leg hand-wrote accent forgiveness.

## Decisions made without Ben

- `ZWGj0K`: the memory hash is not required of V8 (its run addresses differ; replay compares state hashes).
- ESP32: per-step state hashes are not printed; records compare at checkpoints.
- Guide first-read budget raised 8,100 to 8,300 (ESP32 section).
- `xcOG9g`: `wb bench check` should lower and warn (not built).
- Gate: opt-level 2 for five crates on the run path; incremental rebuild cost not measured.

## Ready next

- `xcOG9g` (check warns when a Program will not run compiled); `8iaEa9` (page silent on a delayed feedback loop); `gYKll1` (caseless find over the step budget: a good Qwen perf task); `nCiOLT` (image paints over caption tops); `g69ajT`, `hkJuRT` (gate still over budget).
- `evybaR` (build `dmg`) waits on Ben's shape answer.
- **Not independently reviewed:** ESP32 export (`1c9b2cb6`), the lowering forms (`1fef26ef`), blob caps (`11fbdc92`), the compile cache (`bb56811b`). Good Qwen reviews.
- `ESP32-C3` dogfood `wLDLiN` is unblocked.

## Qwen, session 104

Eight runs on six tasks, three at once. The memory file `qwen-delegation-experiments` has the detail.

- **New and strong:** an open design from a thin brief (W017); four small fixes in one run; reviewing screenshots (found the panel overflow).
- **Wrong:** the C review's "confirmed defect" was not one (applying the fix broke replay; I had relayed it as real). Caption "clipping" was misread by Qwen and by me; the fixing run pushed back correctly.
- **Limit:** the 1-hour cap under load. Reviews and visual fixes took two runs.

## Traps met

- **I force-removed a worktree with unmerged work** → check `git -C <worktree> status` before every remove (delegation.md says so). Rebuilt from the agent's transcript (its Write/Edit calls, `cp`, `sed`, `bench format`); counts matched.
- Three locked-era worktrees remain: `agent-abe44c949b4db838b`, `guideline`, `sonnet-scrub`.

## Prerelease result

At `9d0bc535`: rust ok in 285.1 s, doc ok in 25.8 s, **js failed** on one test under load (the audio fallback, `TLAd5y`); its file passes 11/11 alone. No audio code changed this session.
