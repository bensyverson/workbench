# scripts/page-cadence: what the bundled page's run worker spends while a Program plays

`drive.mjs` (leaf `loRuJ5`, after fmlag67's scratch driver) opens a bundled page in headless WebKit (`sleepy`), with `instrument.html` at the head of the page: it logs every call posted to a worker with its answer and the worker's own time for it, counts the `data-wb-updating` marks, and slows the machine as asked. Every post and answer carries the index of the Worker instance it belongs to, and answers are paired with posts per worker (`cadence-stats.js`, tested in `test/`): the page runs two workers with independent message-id counters, so an id posted to both would otherwise match the wrong answer (leaf uFSS9p). It presses keys (`z x c v b n`, held) after a pointer-down, waits `--seconds`, and prints per op (`liveframe`, the views drawn as the run moves; `liveaudiopull`, the sound; `liveevent`): how many and how many a second, the worker's time per call (median, p95; before the slowdown), the answer's latency (median, p95, max), and the share of the worker the op held (its time times the slowdown, over the wall time). Then the marks shown and the status line's underruns.

`--slow k` makes each worker call k times as long (a busy-wait after `core.run` in the worker's source, `web/host.js`): `--slow 2` stands for a machine at half this one's single-core speed (an M1 MacBook Air against an M5 Pro). `--burn ms` adds a main-thread busy-wait to each browser frame.

```
cargo build -p wb-wasm --target wasm32-unknown-unknown --release
cargo build -p wb-cli --release
./target/release/wb bundle examples/fm-synth/fm-synth.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out <scratch>/fm.html
node scripts/page-cadence/drive.mjs <scratch>/fm.html [--seconds 6] [--slow 1] [--burn 0] [--keys zxcvbn]
```

It writes `<page>.cadence.html` beside the page. [`rate.mjs`](rate.mjs) reads how fast a page's own counter moves in wall time (`node scripts/page-cadence/rate.mjs <page.html> '/Iteration ([0-9]+)/'`): a `.frame` clock that cannot keep up shows as fewer steps a second, which the worker's times alone do not say. The in-process twin, with no page or browser, is `scripts/preview-cost/cadence.mjs`; the native one `cargo test --release -p wb-core --test it a_live_frame_costs -- --ignored --nocapture`.

On the FM synth, 8 s with six keys held, 2026-12-07 (M5 Pro), before (235eeeb8) and after leaf `loRuJ5` (views drawn only when what they read moved; frames paced to at most about half the worker, `web/frame-pace.js`):

| | frames/s | frame work, median | frames' share of the worker | pulls' share | pull latency p95 / max | underruns |
|---|---|---|---|---|---|---|
| before, `--slow 1` | 60 | 9 ms | 50% | 5% | 17 / 18 ms | 0 |
| before, `--slow 2` | 52 | 9 ms (18 ms slowed) | 84% | 7% | 21 / 40 ms | 0 |
| after, `--slow 1` | 60 | 3 ms | 16% | 4% | 8 / 14 ms | 0 |
| after, `--slow 2` | 60 | 3 ms (6 ms slowed) | 31% | 7% | 9 / 30 ms | 0 |
| after, `--slow 4` | 37 | 3 ms | 37% | 13% | 17 / 55 ms | 0 |
| after, `--slow 8` | 20 | 2 ms | 40% | 33% | 27 / 111 ms | 0 |

WebKit's worker clock reads whole milliseconds, so a median is to 1 ms; a share is a sum, so it is finer.

## Traps

- **Answer latency in the hundreds of ms beside ~0 ms work, in a figure from before 2026-12-11** → distrust it: answers were paired by message id across two workers. (confirmed 2026-12-11)
- **`sleepy` says command not found, or the page never opens** → sleepy's folder is unreadable in the sandbox: run the driver with the sandbox off (`project/agents/harness.md`). (confirmed 2026-12-07)
- **It throws "the slowdown patch found no …"** → `web/host.js`'s worker no longer calls `const r = core.run(m.op, m.args);` word for word: update the line in `instrument.html`. (confirmed 2026-12-07)
