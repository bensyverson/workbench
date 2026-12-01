# scripts/stall-probe: why the kit page's frames come late

Builds the published page ([scripts/slice-artifact](../slice-artifact/README.md)) into a temp folder, puts timing spans into that **copy** (the repository's code is not changed), serves it, runs it in headless WebKit (`sleepy`) and reports the gap before each display frame and where the main thread's time went. A gap over 1/15 s is what the run's N001 counts. Findings: [2026-12-01](../../project/2026-12-01-stall-findings.md).

```sh
node scripts/stall-probe/measure.js <scenario…> [--seconds <n>] [--bucket <n>] [--workbench survey|lens|render]
     [--frame none|visible|offscreen] [--bare] [--out <file>.json]
```

| Scenario | What it does |
|---|---|
| `idle` | starts the run and waits |
| `keys` | holds an arrow key 600 ms of each second |
| `edit` | `keys`, and every 5 s changes a `value:` in the text and presses Apply |
| `panes` | `keys`, with every `<details>` open (traces and state shown) |
| `noclick` | starts with a script's click, so a frame is never interacted with |
| `no-traces`, `no-why`, `neither` | counterfactuals: the copy leaves out the trace charts, the why text, or both |
| `inject-span`, `inject-task`, `inject-render` | calibration: a stall of a known size every 120th frame |

`--frame visible` puts the page in an `<iframe sandbox="allow-scripts allow-same-origin">` of another origin; `offscreen` also scrolls the frame out of view and clicks nothing real. `--bare` leaves the spans out (the probe's frame timing stays), to see what the spans cost. A run takes `--seconds` (30 by default) a scenario; `--out` keeps the reports, each long frame included.

**Run calibration first**: `measure.js inject-span inject-task inject-render --seconds 20` must report as many long frames, driver-capped frames and N001 slowdowns as stalls injected. An injected span is named; a task between frames is `(busy outside the spans)`; a heavy repaint is `(idle: the frame came late)`, because most of its time is off the main thread.

## Reading a report

A long frame is put down to the largest share of its gap: a span's own time (names in [`instrument.js`](instrument.js)); `(busy outside the spans)`, main-thread time no span saw (style, layout, garbage collection); or `(idle: the frame came late)`, the main thread free (a throttled frame, a busy compositor, or other load on the machine). A span's share is often well under the gap: a long frame is a late display tick plus a hold.

| File | Holds |
|---|---|
| `measure.js` | builds, patches the copy, serves, drives `sleepy` |
| `instrument.js` | the patches, each naming a text that must be there once |
| `probe.js` | in the page: frames, the heartbeat, the scenario's actions |
| `recorder.js`, `summary.js` | the frame accounting and the report's text (tested in `test/`) |
| `framed.html` | the page around the sandboxed frame |

## Traps

- **A long run looks hung from outside** (`measure.js` has under 1 s of CPU after minutes) → it sleeps while the browser runs, `--seconds` times each scenario; `sleepy sessions list` names the one running. (confirmed 2026-12-01)
- **Other work on the machine makes long frames** (a test suite in another worktree) → record `sysctl -n vm.loadavg` beside a run and rerun quiet before quoting a count. (confirmed 2026-12-01)
- **`sleepy` fails inside the Bash sandbox, and a command naming `eval` or `hash` is refused in a worktree agent** → run with the sandbox off; read results with `sleepy dom`. (confirmed 2026-12-01)
- **A change to a kit line a patch names fails `test/instrument.test.js`** → move the patch in `instrument.js` and rerun calibration. (confirmed 2026-12-01)
- **`performance.now` steps by 1 ms in WebKit** → a single span under 1 ms is noise; read means over many frames. (confirmed 2026-12-01)
