// @ts-nocheck: a fixture for the host's tests (it holds no test of its own; it lives here because a real package's
// files import "kit/define" bare, which kit/ refuses outside test/).
// A particle fountain as a package held in memory, for the tests of a param that build-time code reads
// (run-refusal-review.test.js): neither a game nor a founding example, and it has no picture of any kind. It keeps the
// names those tests plant into and send to: the package `particles`, its example `examples/01.js` with a `wind` param
// and `.maxParticles(500)` (a whole number from 1 to 10000, so a Program built with `$.cap` refuses 0 and 2.5), an
// Event input `burst` taking `{ at }`, and a UI with tiles. It stands in for the draw trial's recorded particles
// package, which the host's tests no longer read (leaf daJRkn).
import { hashText } from "../../../package/index.js";

const FILES = {
  "particles.dialect.js": `import { defineDialect, exact, vector } from "kit/define";
export const particlesDialect = defineDialect({
  name: "particles",
  numberType: "f64",
  types: { vec2: vector(2, "f64") },
  text: (s) => s.live + " of " + s.maxParticles + " particles",
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: { t: "f64", live: "f64", maxParticles: "f64", bursts: "f64" },
  frames: { px: { dims: 2, note: "the box: x to the right and y down from its top left corner", extent: () => ({ min: [0, 0], max: [400, 300] }) } },
  ports: {
    in: { burst: { seam: "Event<{ at: point2@px }>", note: "a burst of particles at a point" } },
    out: {},
  },
});
`,
  "particles.grammar.js": `import { defineGrammar, name, data } from "kit/define";
import { particlesDialect } from "./particles.dialect.js";
export const particles = defineGrammar(particlesDialect, {
  root: "particles",
  params: { slot: "param" },
  constructs: {
    particles: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        maxParticles: { kind: "decl", args: [data("number", { min: 1, max: 10000, whole: true })], once: true, required: true },
      },
    },
  },
});
`,
  "particles.runtime.js": `import { defineRuntime } from "kit/define";
import { particles } from "./particles.grammar.js";
export const particlesRuntime = defineRuntime(particles, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { burst: 8 } },
  init: (record) => ({ t: 0, live: 0, maxParticles: record.maxParticles, bursts: 0 }),
  step: (s, { dt, inputs, params }) => ({
    t: s.t + dt,
    live: Math.min(s.maxParticles, s.live + (params.rate ?? 0) * dt + 60 * inputs.burst.length),
    maxParticles: s.maxParticles,
    bursts: s.bursts + inputs.burst.length,
  }),
});
`,
  "particles.ui.js": `import { defineUI } from "kit/define";
import { particles } from "./particles.grammar.js";
export const particlesUI = defineUI(particles, {
  tiles: {
    health: { title: "Health", place: { splitRight: "stage", size: 0.3 }, body: [{ kind: "stat", label: "live", value: "live", max: "maxParticles" }] },
  },
});
`,
  "examples/01.js": `import { particles } from "../particles.grammar.js";

export default ($) => particles("fountain")
  .param("rate", { value: 60, min: 0, max: 400 })
  .param("wind", { value: 0, min: -100, max: 100 })
  .maxParticles(500);
`,
};

/** The fountain package, as the { path: text } map a host holds, its manifest hashed. */
export async function fountainPackage() {
  const files = {};
  for (const [p, t] of Object.entries(FILES)) files[p] = await hashText(t);
  const manifest = { name: "particles", version: "0.1.0", kit: "0.5", description: "A particle fountain with a cap: a build-time param fixture.", entry: { dialect: "particles.dialect.js", grammar: "particles.grammar.js", ui: "particles.ui.js", runtime: "particles.runtime.js" }, modules: [], examples: ["examples/01.js"], files };
  return { ...FILES, "wb-package.json": JSON.stringify(manifest, null, 2) + "\n" };
}
