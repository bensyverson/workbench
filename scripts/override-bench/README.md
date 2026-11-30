# scripts/override-bench: what one argument-override rebuild costs

A Grip drag previews an argument override on every pointer move, in the page's main thread, so the rebuild must stay far below a display frame (16.7 ms). This tool times the host's own rebuild, `Loaded.rebuild(part, params, { args })` ([kit/page/host/load.js](../../kit/page/host/load.js)): kit/define's `run(fn, { args })`, for a preset and for a workbench file, whose check runs in it (since 2026-11-30, leaf `KqqQ6G`; the records below call a workbench file a glue, and were built by kit/compose). It does not time what the page does with the record after (kit/run's rebuild of the part, the Kernels compiled again), which an override does not change.

```sh
node scripts/override-bench/bench.js                       # 2000 timed rebuilds of each kind per workbench, after 500 untimed
node scripts/override-bench/bench.js --n 3000 --warm 800   # the records below
node scripts/override-bench/bench.js --json
```

Three workbenches of different size ([`bench.js`](bench.js), `WORKBENCHES`), each a living example under `examples/`: the survey's glue (three parts, `examples/survey/workbench.js`), the render fixture's glue (two parts, `examples/render/workbench.js`), and the lens bench played as a preset (one part, two lenses, `examples/lens`). Each is loaded as the page loads it. Before it times anything, the tool checks that the override reaches the record (a wrong address would time one thing twice). For each, a rebuild with one argument overridden (the value moves, as a drag's does) and the same rebuild with no override are timed in turn, so whatever else the machine is doing falls on both alike; the tool prints each one's median, 95th percentile and worst, and the difference of the medians: what the override adds.

## Reading it

Compare the medians, and the difference of the two medians within one run. The 95th percentile and the worst move with the machine's other work (garbage collection, other processes): on a busy machine two runs of the same code differ by up to a quarter in the median and several times in the worst. To compare two versions of the kit, run each twice, alternating.

## Records

**The workbench file through `run`** (2026-11-30, leaf `KqqQ6G`; Node 26.13.1, an Apple silicon laptop with other agents' work going on; `node scripts/override-bench/bench.js --n 1500 --warm 500`, two runs of each kit, alternating, the earlier kit being `git archive 05e993b kit examples scripts` run from outside the repository; medians of the overridden rebuild in ms):

| Workbench | kit/compose (`05e993b`) | kit/workbench |
|---|---|---|
| survey (3 parts) | 0.745, 0.893 | 0.840, 0.963 |
| render fixture (2 parts) | 0.331, 0.365 | 0.479, 0.473 |
| lens bench (preset, 1 part) | 0.066, 0.067 | 0.064, 0.064 |

A workbench file's rebuild costs about 0.1 ms more (the whole check runs, and each part is lowered); a preset's is unchanged. All are far below a frame.

**The list today** (2026-11-29, leaf `daJRkn`; Node 26.13.1, an Apple silicon laptop with other agents' test runs going on; `node scripts/override-bench/bench.js --n 3000 --warm 800`, one run; medians in ms):

| Workbench | Override | No override | The override adds |
|---|---|---|---|
| survey (glue, 3 parts: site, rover, tally) | 1.061 | 1.038 | 0.023 |
| render fixture (glue, 2 parts: pins, tag) | 0.368 | 0.361 | 0.006 |
| lens bench (preset, 1 part, 2 lenses) | 0.064 | 0.060 | 0.004 |

**The table below was measured on other workbenches, and this tool no longer loads them** (2026-11-29, leaf `daJRkn`): the draw trial's playable demo (`scripts/draw-trial/massaged/2026-11-26-compose/playable.js`, a glue of three parts on the older picture path, which is being deleted) and the Lens Bench trial's Sonnet run (`scripts/lens-trial/runs/2026-11-29-sonnet`), as its glue (one part, four surfaces) and as its double-gauss example played as a preset (eleven surfaces). Both are trial records. `bench.js` at commit `de27674` holds that list, and so reproduces the table while the kit still loads those packages. Its figures stay as the record of issue `BpoRVB`; they are not comparable with the table above.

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

Rerun this when the builder's call path changes (kit/define's `grammar.js`, `sites.js`, `params.js`; kit/page/host's `load.js`, kit/workbench's `check.js`).
