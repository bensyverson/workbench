# scripts/workbench-dialect-spike: the glue written as a Dialect

A spike (leaf `lE1NU0`, 2026-11-29), kept as a record and not as code to build on. It asks whether the workbench level (today a glue module written with kit/compose's hand-written builder) could be a Grammar and Dialect made with the Definition API, like every other level of the kit. The findings, the table of what the API could not express, and the recommendation are in [the spike's findings](../../project/2026-11-29-workbench-as-a-dialect-spike.md). Nothing under `kit/` was changed.

## Run it

All three run in Node from the repository root, need no browser, and end with `all assertions held` (the first has no assertions; it prints what the kit answered).

```
node scripts/workbench-dialect-spike/probes/api-limits.js   # what the Definition API does with a builder, a handle, a recursive shape, a root check
node scripts/workbench-dialect-spike/run.js                 # the three ports built, compared, played; diagnostics; an address and its override
node scripts/workbench-dialect-spike/probes/nesting.js      # a composition as a part: today, and with the workbench Dialect
```

## What each file shows

| File | Shows |
|---|---|
| `workbench.dialect.js` | the Dialect: five keys the API demands of a language with no lambdas, and nothing else |
| `workbench.grammar.js` | the Grammar: `.clock`, `.part`, `.edge`, `.wire`, `.tabs`, `.split`, `.stack`, `.show`, `.offer`, `.accept`, and the checks a Program's own text allows (codes `G1xx`) |
| `elaborate.js` | the part the API has no place for: the record turned back into kit/compose calls, each S diagnostic placed at the workbench Program's line, the clock check, and nesting by flattening (codes `G2xx`, `G3xx`) |
| `load.js` | a Node loader: the workbench Program through kit/define's `run`, each part's Program from the file it names, and the object kit/page/host's `createSession` takes |
| `run.js` | part 1's evidence |
| `ports/views/` | `examples/views/workbench.js`, ported: one workbench Program and a Program file per part |
| `ports/camera/` | `scripts/camera-trial/fixtures/leg/workbench.js` (the reduced Virtual Camera reference), ported |
| `ports/fm/` | an FM synth sketch: two voices of one package (the host tests' `voice` fixture) and a mixer (`mixer-package.js`, held in memory) |
| `probes/api-limits.js` | probe 1: the API's edges |
| `probes/nesting.js` | probe 2: nesting against kit/compose and kit/run as they stand, then with this Dialect |

## Traps

- **The folder imports the kit by relative path and its Programs import bare names (`"workbench"`, a package's name)** → it is in `tsconfig.json`'s `exclude`, and it holds no `test/` folder: `npm test` must never pick it up. (confirmed 2026-11-29)
- **A slot named `frame`, `out` or `in` is refused (D031), so the glue's `.frame` is `.edge` here** → keep the rename if this Grammar is ever dogfooded; the reason is in the findings' table, row 7. (confirmed 2026-11-29)
