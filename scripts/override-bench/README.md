# scripts/override-bench: what one argument-override rebuild costs

A Grip drag previews an argument override on every pointer move, in the page's main thread, so the rebuild must stay far below a display frame (16.7 ms). This tool times the host's own rebuild, `Loaded.rebuild(part, params, { args })` ([kit/page/host/load.js](../../kit/page/host/load.js)): for a preset, kit/define's `run(fn, { args })`; for a glue, kit/compose's `callGlue(…, { args })` and the composition's build. It does not time what the page does with the record after (kit/run's rebuild of the part, the Kernels compiled again), which an override does not change.

```sh
node scripts/override-bench/bench.js                       # 2000 timed rebuilds of each kind per workbench, after 500 untimed
node scripts/override-bench/bench.js --n 3000 --warm 800   # the records below
node scripts/override-bench/bench.js --json
```

Three workbenches of different size ([`bench.js`](bench.js), `WORKBENCHES`): the draw trial's playable demo (a glue of three parts, `scripts/draw-trial/massaged/2026-11-26-compose/playable.js`), and the Lens Bench trial's Sonnet run (`scripts/lens-trial/runs/2026-11-29-sonnet`) as its glue (one part, four surfaces) and as its double-gauss example played as a preset (eleven surfaces). Each is loaded as the page loads it, with the lens trial checker's Node environment. For each, a rebuild with one argument overridden (the value moves, as a drag's does) and the same rebuild with no override are timed in turn, so whatever else the machine is doing falls on both alike; the tool prints each one's median, 95th percentile and worst, and the difference of the medians: what the override adds.

## Reading it

Compare the medians, and the difference of the two medians within one run. The 95th percentile and the worst move with the machine's other work (garbage collection, other processes): on a busy machine two runs of the same code differ by up to a quarter in the median and several times in the worst. To compare two versions of the kit, run each twice, alternating.

## Records

Node 26.13.1, an Apple silicon laptop with other agents' test runs going on; `--n 3000 --warm 800`; two runs of each kit, alternating; medians in ms.

| Workbench | Kit | Override | No override | The override adds |
|---|---|---|---|---|
| draw compose demo (glue, 3 parts) | before `BpoRVB` (commit `cf49204`) | 4.020, 3.277 | 4.012, 3.263 | 0.008, 0.015 |
| | after (override applied at the call) | 3.366, 3.387 | 3.343, 3.367 | 0.024, 0.020 |
| lens doublet (glue, 1 part, 4 surfaces) | before | 0.856, 0.854 | 0.853, 0.850 | 0.004, 0.004 |
| | after | 0.880, 0.862 | 0.873, 0.855 | 0.007, 0.006 |
| lens double-gauss (preset, 11 surfaces) | before | 0.288, 0.284 | 0.282, 0.279 | 0.005, 0.005 |
| | after | 0.297, 0.297 | 0.292, 0.289 | 0.005, 0.008 |

2026-11-29, issue `BpoRVB`: applying the override at the call, inside the builder, added about 0.01 ms to a 3.3 ms rebuild (0.3%) and 0.003 ms or less to the others; the differences between the "before" and "after" medians themselves are within the run-to-run noise. The rebuild itself dominates (calling the glue or the Program again, and for a glue the composition's check and build), not the override. The "before" figures were taken by running this tool beside an extracted copy of the kit at that commit (`git archive cf49204 kit`), with the same workbench folders.

Rerun this when the builder's call path changes (kit/define's `grammar.js`, `sites.js`, `params.js`; kit/compose's `glue-load.js`).
