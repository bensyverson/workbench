# Pressure test: Lens Bench and Scene in Bench

*2026-12-03, session 39.*

## Why

Ben (2026-12-03): "Let's move Lens and Scene to bench as a pressure test. If the DX is horrible, and the agent struggles with the friction, that tells us that Bench is either not the right language for Libraries, or we need to improve the DX." The wider question is whether the kit can stop relying on trusted runtime JavaScript, which has no path to a GPU or wasm, no budgets and no oracle.

> **Ruled (Ben, 2026-12-03):** "eventually we will either: 1. Lower JS using QuickJS or some other method. 2. Retire runtime JS in favor of Bench or some other language. The entire reason for our DSL composition system to exist is to allow agents to write code that looks very high level and is quite token efficient, but can lower down to any backend including C, wasm or GPU. If there's a JS escape hatch, the agent will take it every time, and then all we have is an overly complicated web app builder." So the pressure test does not ask whether to keep the escape hatch, only what has to be true to remove it.

> **Ruled further (Ben, 2026-12-03):** "it's reasonable for the UI portion to use JS, because we have decided that Packages *may* use JS for drawing custom elements. But that should not be the default. To the greatest extent possible, we should dogfood our own UI DSL, and call out exceptions clearly and loudly. The reason is that our own UI can lower. Packages should not be shipping renderers in JS, because that's not view code." Read as: a renderer that computes a picture (the `scene` package's, a path tracer) is computation and belongs in Bench. Of the kit's UI today, UI lambdas (tiles, Grips, reads) lower; a Panel's `layout` and a view's `render` are still JavaScript functions, so they are not yet "our own UI that can lower".

## Reading

"Lens" is the `lensbench` package's computation (`examples/gallery/lens-bench/lensbench/optics/`) and "Scene" the `scene` package of the `designed-camera` composition. Passed over: the virtual camera's small thin-lens `lens` package, which would test little.

## Shape

Package libraries (CPU tier stage 4) and Bench runtimes (stage 5) are not built ([the CPU tier draft](2026-11-27-cpu-tier-draft.md)). So the test is of the language first: the computation is rewritten in Bench and checked against the JavaScript it replaces, on today's kit, with no kit change. How a package would ship and call it is what stage 4 is designed from afterward.

1. **Harness** (`scripts/bench-port`): lowers a leg's Bench against declared entry signatures, says each entry's tier and Needs and what a GPU target refuses, and compares results with the original JavaScript.
2. **Blind legs**: Sonnet and at least one Haiku, given the kit's docs, the original JavaScript, the task and the checker. They report difficulty, what they guessed, what could not be said and what they bent.
3. **Findings**: what to change in Bench or its diagnostics, whether Bench is the right language for libraries, and what stage 4 must offer.
