# Epidemic explorer, in Bench

An SIR model (healthy, sick, recovered) as a Bench package with five Controls, a chart with the peak marked and a readout of R0. It is the non-game entry of [the gallery](../gallery/README.md).

Vendored from the Sonnet leg of the E2E release trial (`~/wb-trials/2026-12-08-e/epidemic-sonnet`, [findings](../../project/2026-12-08-e2e-release-trial-findings.md)), chosen over Haiku, DeepSeek and Qwen (all 5/5 checks) for the richest page: three curves, the peak marked with a line, five Controls and a peak readout. The leg wrote it from the release's docs alone; the only change here is the file name (`program.bench` to `epidemic.bench`). `wb bench check examples/epidemic/epidemic.bench` is clean and the package's `wb-package.json` hash is the leg's.

| Path | Is |
|---|---|
| `epidemic.bench` | the Program: `Outbreak()` with people, spread, recovery, sick and days |
| `packages/epidemic/` | the package: the builder, the SIR integration, the `ui` block (chart, Controls, Peak) |

```sh
wb bundle examples/epidemic/epidemic.bench --title "Epidemic explorer" --out epidemic.html
```
