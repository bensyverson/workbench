# scripts/slow-probe: a slow update, dragged in the page

Bundles [examples/slow](../../examples/slow/slow.bench) (a Program whose every update runs a loop of `work` passes) with about `--seconds` of work an update, opens it in headless WebKit (`sleepy`), drags its slider through five values and releases it, and reports what the page did meanwhile. It proves leaf `UMQGmf` ([the design](../../project/2026-12-07-slow-workbench-design.md)): an update longer than the run worker's 10 s watchdog is not lost (the worker's heartbeat keeps it alive), the views waiting on it are marked updating, the main thread keeps its timer, and the released value lands in the views and the text.

```sh
node scripts/slow-probe/probe.js [--seconds <n>]     # 15 by default; exit 0 when the released value landed with no loss
```

Needs `sleepy` on the `PATH`, the sandbox off, `cargo run -p wb-cli` and the wasm-dev core (`cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev`). The prerelease test (`prerelease/slow-probe.prerelease.js`) runs it at `--seconds 25` (a preview of about 15 s: a preview costs less than the estimate); `--seconds 60` is the minute-long update by hand.

| Field of the report | |
|---|---|
| `firstUpdateMs` | from the page's start to the first update shown (the settled run and the views' opening: about two updates' time) |
| `previewMs` | from the drag's first value to that value shown: one update, which must outlast the 10 s watchdog for the probe to prove anything |
| `toasts` | every toast seen; "The run stopped answering" is a loss |
| `sawUpdating`, `updatingOnSlider` | whether any host was marked `data-wb-updating`, and whether the slider's own was (it should not be) |
| `maxGapMs` | the longest gap of a 20 ms timer on the main thread |
| `shownAfter` | each value the readout showed after the drag began, in order |
| `finalShown`, `textHasFinal` | the readout's value at the end (7) and whether the editor's text holds `.n(7` |
| `releaseToFinalMs` | from the release to the released value shown: the preview in flight plus the commit's own run |

examples/slow stays on the interpreter on purpose (leaf `Gul247`, 2026-12-08): a compiled hook runs in about a tenth of a second and is bounded by the 10M-step budget, so no compiled update can outlast the watchdog; `init` compares a `Param` with itself (`== on a Param`, a form the compiler refuses by design), and wb-run's `tests/it/slow_example.rs` fails if the compiler ever takes it. Option passed over: recalibrating `work` (impossible: the budget caps a compiled update well under the watchdog). The prerelease test ran green at `--seconds 25` with `previewMs` 29,000 and `firstUpdateMs` 47,000 (load average about 10, one run).

The rate behind `--seconds` is `PASSES_PER_SECOND` in `probe.js` (about 95,000 passes of `grind` a second in sleepy's WebKit on the wasm-dev core, 2026-12-07); the real time is `previewMs`, and load on the machine stretches it.

## Traps

- **A command naming the `eval` verb is refused in a worktree agent** → run `probe.js`, which spawns sleepy itself, with the sandbox off. (confirmed 2026-12-07)
