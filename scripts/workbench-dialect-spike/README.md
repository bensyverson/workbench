# scripts/workbench-dialect-spike: the glue written as a Dialect

A spike (leaves `lE1NU0` and `wPQDbH`, 2026-11-29), kept as a record and as the throwaway a blind dogfood will be run against, not as code to build on. It asks whether the workbench level (today a glue module written with kit/compose's hand-written builder) could be a Grammar and Dialect made with the Definition API, like every other level of the kit. The findings, the table of what the API could not express, and the recommendation are in [the spike's findings](../../project/2026-11-29-workbench-as-a-dialect-spike.md); its last section, "The one-file form", describes the code as it stands. Nothing under `kit/` was changed.

A workbench Program is **one file**: each part's Program is built in it with its own package's builder and handed to the workbench as a value, and wires, edges and layouts name a part's ports, frames and views by its handles.

```js
import { workbench, page } from "workbench";
import { <package> } from "<package>";

export default ($) => {
  const <part> = <package>("<part>")…;
  return workbench("<name>")
    .clock("<display | none>")
    .part(<part>)
    .edge(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, offset: [<x>, <y>] })   // or "fit", or an anchor
    .wire(<part>.out.<port>, <part>.in.<port>, { rename: { … }, set: { … }, delay: true })
    .wire(page.out.<control>, <part>.in.<input>)
    .stack("<node>", [<part>.view.<view>, <part>.view.<view>])
    .tabs("<node>", [<part>.view.<view>, "<generated view>"])
    .split("<node>", "<row | column>", [<fraction>, <fraction>], ["<node>", "<node>"])
    .show("<node>");
};
```

The file-per-part form the spike first had (a workbench Program naming each part's Program file by path), and its nesting probe (`probes/nesting.js`), were retired on 2026-11-29: Ben ruled one file per workbench, and nesting is parked. Both are at commit `753d6c3`.

## Run it

Both run in Node from the repository root and need no browser. The second ends with `all assertions held`; the first has no assertions and prints what the kit answered.

```
node scripts/workbench-dialect-spike/probes/api-limits.js   # what the Definition API does with a builder, a handle, a recursive shape, a root check, a ref inside a shape, two Programs in one run
node scripts/workbench-dialect-spike/run.js                 # the three ports built, compared, played; fourteen wrong Programs; the clock in the record; addresses and overrides
```

To load a Program of your own: `loadWorkbenchProgram({ packages: { <name>: <its files by path> }, text: <the file's text> })` from `load.js` gives `{ record, diagnostics, composed, plan, loaded }`; `print(diagnostics)` writes them as `<file>:<line>: <code> <message>`, and `loaded` is what kit/page/host's `createSession` takes.

## What each file shows

| File | Shows |
|---|---|
| `surface.js` | the module a Program imports as `"workbench"`: a wrapper around the generated builder that turns each part's Program and each handle into the data the Grammar takes, and keeps each part's builder. The measured cost of "Programs as argument values" |
| `workbench.grammar.js` | the Grammar the wrapper feeds: `.clock`, `.part`, `.edge`, `.wire`, `.tabs`, `.split`, `.stack`, `.show`, a part as a `name("part")`, a handle as a shape holding a `ref("part")`, layout nodes as `name("node")` and `ref("node")`, and the checks a Program's own text allows (codes `G1xx`) |
| `workbench.dialect.js` | the Dialect: five keys the API demands of a language with no lambdas, and nothing else |
| `stack.js` | two stack tricks (V8 only): the wrapper's frames hidden from kit/define's site reader, and a workbench call's place handed to kit/compose |
| `elaborate.js` | the part the API has no place for: the record turned back into kit/compose calls, each made at the workbench Program's own line, kit/compose's messages put in this surface's words, and a layout loop (`G109`). The declared clock goes to kit/compose's `.clock`, which judges it (S122, S123) and writes it into the composed record |
| `load.js` | a Node loader: the file's function called as kit/compose's `callGlue` calls a glue's (kit/define's `run` refuses two Programs in one file), then the object kit/page/host's `createSession` takes (codes `G3xx`) |
| `run.js` | the evidence |
| `ports/views.js` | `examples/views/workbench.js`, ported |
| `ports/camera.js` | `scripts/camera-trial/fixtures/leg/workbench.js` (the reduced Virtual Camera reference), ported; the lens is named `gauss`, since a part's name is an identifier |
| `ports/fm.js` | an FM synth sketch: two voices of one package (the host tests' `voice` fixture) and a mixer (`ports/mixer-package.js`, held in memory) |
| `probes/api-limits.js` | the API's edges |

## Codes

`B` codes are the generated builder's, `S` codes kit/compose's. The spike's own:

| Code | Says |
|---|---|
| `G101` | a place was handed the wrong kind of handle, or text where a handle goes |
| `G103` | a stack holds views only |
| `G105` | a part named `page`, or a node named like a generated view |
| `G106` | a split's fractions: one per item, each above 0 |
| `G107` | `.frame(…)`: a workbench says `.edge(…)` |
| `G108` | `.part(…)` was handed something that is not a part's Program |
| `G109` | a layout node holds itself |
| `G300` | the file's code threw (a misspelled part is JavaScript's own ReferenceError) |
| `G301` | the default export is not a function, or did not return the workbench's chain |
| `G305` | the file's code reads `$`: a workbench has no params |

## Traps

- **The folder imports the kit by relative path and its Programs import bare names (`"workbench"`, a package's name)** → it is in `tsconfig.json`'s `exclude`, and it holds no `test/` folder: `npm test` must never pick it up. (confirmed 2026-11-29)
- **A slot named `frame`, `out` or `in` is refused (D031), so the glue's `.frame` is `.edge` here, and `workbench(…).frame` is a handle side, not a method** → `surface.js` answers `.frame(…)` with `G107`; keep that if the surface changes. (confirmed 2026-11-29)
- **Every diagnostic points at a line of `surface.js`, or a browser other than Chrome shows wrong lines** → the sites depend on `stack.js`'s `Error.prepareStackTrace`, which only V8 has; run in Node, and call the generated builder only inside `unseen`. (confirmed 2026-11-29)
- **`run(…)` on a one-file Program answers B016** → kit/define's `run` builds one Program per file; load it with `load.js`'s `loadWorkbenchProgram`, never with `run`. (confirmed 2026-11-29)
