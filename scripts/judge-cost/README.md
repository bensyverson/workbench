# scripts/judge-cost: what judging a build-time param costs the render check

The render check ([kit/page/host/view-check.js](../../kit/page/host/view-check.js), `renderDiagnostics`) asks the host's judge about every value a view's markup can send, on each of the run's first four frames. For a param, the judge asks the run ([kit/run](../../kit/run/README.md)'s `run.refusal`), and for a param build-time code reads the run answers by calling the host's `build`: a value that fits the declaration may still be one the Program refuses (N017). This tool times what that costs, and what the check adds to a text built again.

```sh
node scripts/judge-cost/measure.js                     # 200 timed checks of each arm per input, after 50 untimed
node scripts/judge-cost/measure.js --n 20 --warm 5     # the records below
node scripts/judge-cost/measure.js --json
```

**The first table.** The preset is a particle fountain (the draw trial's particles package, `scripts/draw-trial/massaged/2026-11-26-compose/particles`, example `01.js`), planted with a build-time param `cap` (the most particles alive, `.maxParticles($.cap)`, declared 1..400) and one render view whose markup holds one input. Each input is checked in two arms, taken in turn so that whatever else the machine is doing falls on both alike: bound to `rate`, which only run-time code reads (no build), and bound to `cap`. It prints each arm's median, the difference, how many times the host's build was called in one check, and the W diagnostics each arm found.

**The second table.** `reloadText` runs the check on every text built again (an Apply, a write-back, an undo). On the render fixture (`examples/render`: two parts, three render views) it times the whole reload of a one-pin edit, and the check alone on its result.

## Reading it

A build costs what the Program costs to run again (about 1 ms for this preset), and the check pays one per distinct value an input can send: the run keeps a value's answer while the part's params and record stand and nothing but frames is logged, so the four frames and the two phases (a preview and a commit) share it. How many values an input can send is kit/view's input model (`input-states.js`): every step of a range input, a few probes of a number input, one for a button. Compare medians within one run; the 95th percentile moves with the machine's other work.

Besides the run's kept answer for a param, the host keeps two more (leaf `jol6eF`, 2026-12-02, [host README](../../kit/page/host/README.md#the-render-check-at-load), "What a judgment costs"): whether a target can be written back, and what building an argument gives. The records below are of the build-time param alone and still stand.

## Records

Node 26.13.1, an Apple silicon laptop with other agents' test runs going on (load average about 20); `--n 20 --warm 5`; medians in ms. 2026-11-29, issues `j1ANbZ` (the run judges a build-time param by building) and `04M7fS` (a text built again is checked again).

| Input bound to the param | Run-time param | Build-time param | Building adds | Builds per check |
|---|---|---|---|---|
| `<input type="range" min="1" max="400" step="1">` | 254.8 | 629.4 | 374.5 | 400 |
| `<input type="number" min="1" max="400" step="1">` | 4.6 | 6.9 | 2.3 | 3 |
| `<button wb-value="100">` | 2.4 | 3.4 | 1.0 | 1 |

A second run the same day gave 273.9 and 674.4 for the range input, 4.6 and 6.9 for the number input, 2.3 and 3.2 for the button. The number input's build-time arm finds a W009 (it can send 1.5, and the Program takes whole numbers: N017), which is the check doing its job.

Before the run kept a value's answer between questions, the same range input cost 3200 builds a check (400 values, a preview and a commit each, on four frames) and 3147 ms against 262 ms (`--n 3 --warm 1`, the same day, the tree before `judged` was added to kit/run's scheduler.js); the number input 28 builds and the button 4.

So the cost of judging by building is one build per value the input model lists: nothing to notice for a button, a select or a number input, and about 0.4 s of load time for a 400-step range input on a param the Program reads at build time, on top of the 0.25 s such a range input already costs with no build (3200 questions to the judge). The decision this measures is recorded on issue `j1ANbZ`: the alternative was to catch and revert in the event path alone, which costs nothing here and leaves the check passing a value the host refuses.

| A text built again (`reloadText`, the render fixture) | ms |
|---|---|
| the whole reload, its render check included | 10.6 |
| the render check alone, on the reload's result | 8.5 |

So the check is about four fifths of a reload on this fixture: a write-back or an Apply that took about 2 ms to build takes about 10 ms. A view with a wide range input pays that input's whole check each time (the first table).
