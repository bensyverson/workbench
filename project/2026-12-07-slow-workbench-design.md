# A slow workbench stays interactive: the design (leaf UMQGmf)

2026-12-07, slow67. Ben: "If someone creates a workbench that takes 1 minute per update, I still want to be able to grab a slider and drag it interactively without blocking the main thread / UI, and just have the values update opportunistically, always sending the final value when I release."

**Ruled before this doc** (the leaf's note, from Ben's update-ID pattern): build (a) liveness by heartbeat and (c) an "updating" mark; drop (b) preempting a preview in flight (a restart replays the run's log, which re-runs the slow work, so it costs more than waiting). The coalescer in `web/coalesce.js` already is the update-ID pattern (one call in flight per worker, the newest waiting preview replaces older ones, a release is a commit never dropped) and stays as it is.

## What breaks today

The page thread never waits: the run is on its own worker and previews coalesce. But the runner's watchdog (`web/runner.js` `WATCHDOG_MS`, 10 s) times each call from its post to its answer, so it cannot tell a healthy 60 s update from a hang. A call that runs past 10 s is lost, the recovery replays the same work, and after three losses in 60 s the page gives up. A slow workbench does not work at all. A view also shows nothing while it is stale.

A 60 s update fits inside the budgets: a step is a loop pass or a call (`[decide.budgets]`), and a pass may do many operations, so 10 million steps (a run hook's budget) can take minutes.

## (a) Liveness by heartbeat

**Where a beat comes from.** Every engine already counts steps, so the beat rides on the step count, with no clock in the core:

- **The interpreters** (bench-eval's tree walker and bench-ir's interpreter) count through `bench_rt::Meter::tick`. Every `BEAT_STEPS` (65,536) steps it calls `bench_rt::beat()`, a process-wide hook the host installs with `bench_rt::set_beat(Some(f))`; with none installed (natively, the CLI, the tests that do not set it) it does nothing. A hook, not an import in bench-rt: bench-rt is a plain library linked natively and into other wasm modules (bench-wasm-check, the parity tools) that must not need an import.
- **The compiled engine.** A compiled module counts its steps in the run block (`rb::STEPS_LEFT`, counting down), so the tick is inline wasm. The emitter adds one function import to every module, `env.rt_beat() -> ()`, and a tick calls it when the steps left are a multiple of `BEAT_STEPS` (after the trap check: one `and`, one `eqz`, one branch a tick). The core exports `rt_beat`, which is `bench_rt::beat()`; `web/compiled.js`'s `instantiate` resolves it by its generic rule (`env` takes the core's export of that name), so the thin layer learns no new name for it. bench-lir's own machine (the native compiled-code engine) beats on the same count, so the two compiled engines stay alike.
- **The host.** wb-wasm imports `env.beat()` and installs it as the hook when the editor core's or the run worker's session is made (wasm only). `web/compiled.js`'s `coreImports(getExports, onBeat)` provides `beat`; the worker's `onBeat` posts `{ beat: true }` to the page at most once per `BEAT_MS` (250 ms, by `performance.now()`), so the page hears from a working worker about four times a second whatever its step rate.

How often: 65,536 steps are about 40 ms of the wasm interpreter's tightest loop (`while i < k { i += 1 }`, 0.64 µs a pass in node on the wasm-dev build) and far less compiled, so the JS call costs nothing measurable; a heavy step stretches the gap (examples/slow's 64-statement pass, about 10 µs in WebKit, beats about every 0.7 s), but it stays far below the watchdog unless one step runs for a sizable fraction of a millisecond times 65,536, which only a step-free core function over millions of cells could approach. The beat is also not a clock: the worker throttles by `performance.now()`.

**The ABI.** No frame or wire layout changes, so `VERSION` is not bumped and `web/abi.js` is not regenerated. What changes is the set of imports, which the frame version does not cover (the compiled-code imports `instantiate`, `release`, `call` are not in wb-abi either): a page whose `coreImports` lacks `beat` cannot instantiate the new core, and the page and the core ship together in one bundle.

**What the watchdog measures.** Silence, not answer time: the runner keeps one timer, armed while the worker owes the page anything (a job posted, a live call posted, or a slice it said was coming) and re-armed by every message the worker sends, a beat included. It fires after `WATCHDOG_MS` with no word from a worker that owes one. A dead loop with no steps (none exists in Bench: every loop pass is a step) or a hang in the host is still caught; a long healthy call is not. `WATCHDOG_MS` stays 10 s.

## (c) The "updating" mark

**Keyed on** the run worker owing the page an answer for longer than `UPDATING_MS` (250 ms): `createRunner`'s new `onBusy(true)` hook fires then, and `onBusy(false)` when it owes nothing. A fast workbench (every answer under 250 ms) never shows it. The state is the runner's, which already knows what is owed; it knows nothing of what a call is for.

**Which views.** The page knows no part, so it cannot name the views whose part is recomputing. What it knows generically: each subtree the run worker draws hangs from a host the editor core made (a node from `VIEW_NODE_BASE` up whose parent is below it). While the run worker is busy, every such host is marked, except the one holding the node of the gesture in flight (the slider being dragged stays undimmed: it is not stale, and the person is using it). During a rebuild every part does recompute, so every run-drawn view is stale until the answer; the core then redraws only those whose part moved, and the mark comes off all of them together. Naming exactly the views a call will change needs the core to say so before it computes, which a single synchronous call cannot do (a split into a cheap "stale" answer and a `MORE` slice would let a second intermediate preview be computed in full behind the first, which costs Ben's case a whole extra update); parked, see below.

**Where it is drawn.** `dom.js` sets `data-wb-updating` on each such host; `host.css` dims the host's children (opacity, with a short transition) and draws a small "updating" badge from the host's `::after`, absolutely placed in the tile body (`.wb-body` is positioned). The last good drawing stays: nothing is cleared until the answer's patches replace it. No workbench word enters `web/`.

## The release

Unchanged and already right: the release is a commit to the editor core, applied at once (the text shows the final value), and it supersedes its node's waiting previews; the commit's run job waits behind the preview in flight (latest job wins) and then lands. So the final value appears in the views at most one update after the preview in flight ends.

## Tests (as built)

- bench-rt: `Meter::tick` calls the hook every `BEAT_STEPS`. bench-eval and bench-lir: a Bench loop beats. bench-wasm: the emitted module imports `env.rt_beat` and a run past `BEAT_STEPS` calls it.
- web, fast suite: the real wasm core calls `beat` during a long live call; the worker's beat is throttled; a fake worker that holds a call for several watchdog periods while beating is not lost and its answer lands, and one that falls silent is lost one watchdog after its last word (the watchdog shortened in the test, so the proof scales); `onBusy` turns on after `UPDATING_MS` and off with the answer; `dom.updating` marks the run-drawn hosts but the gesture's.
- prerelease: `examples/slow/` (a Bench loop whose `work` param sets the time per update) bundled and driven in headless WebKit through `sleepy` (`scripts/slow-probe/`): a slider dragged through five values and released on an update longer than the watchdog; asserted: no toast (no loss), the released value in the views and the text, the views marked updating and the slider's host not, the main thread's timer never late by a second.

**Results** (`node scripts/slow-probe/probe.js --seconds <n>`, 2026-12-07, load average about 20 from other agents' builds): at `--seconds 15` (3,000,000 passes of the then 32-statement pass; the example now has 64, to fit a minute in the step budget) the drag's first preview took 15.8 s, longer than the 10 s watchdog, with no loss: the readout went 1, 2, 7 (the previews 3 to 6 were dropped by the coalescer, the release superseded the waiting preview), the release landed 32.3 s after it (the preview in flight, then the commit's run), the views were marked updating and the slider's host was not, and the main thread's 20 ms timer was never more than 30 ms late. At `--seconds 60` (5,700,000 passes): the first update shown took 117.2 s from the page's start (the settled job runs `init` about twice, so about 58 s an update), the drag's first preview 45.5 s, no loss, readout 1, 2, 7, the release landed 91.6 s after it, the views marked updating and the slider's host not, the main thread's timer never more than 31 ms late. Before the change such a preview was lost at 10 s and replayed (the leaf's description); that was not rerun in the page.

## Parked

- **Exactly the views whose part recomputes** (not every run-drawn view): needs the core to name a call's stale views before computing; un-park if dimming views that turn out unchanged confuses people.
- **Preempting a preview in flight** (b): dropped by the ruling above.
