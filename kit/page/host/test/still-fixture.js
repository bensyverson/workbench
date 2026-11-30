// @ts-nocheck: a fixture for the host's tests (it holds no test of its own; it lives here because a real package's
// files import "kit/define" bare, which kit/ refuses outside test/).
// A timeless workbench held in memory: a lens package (one focal-length knob, a shared number Control) and a camera
// package that reads the lens's focal length. Neither has anything to animate, so both step on demand and the glue
// declares `.clock("none")`: the run steps only when an input arrives. Neither is a game nor a founding example.
import { hashText } from "../../../package/index.js";

/** One package's files: a Dialect with the given state and ports, a Grammar, a demand runtime, a UI with one view. */
const files = (n, o) => ({
  [`${n}.dialect.js`]: `import { defineDialect, exact } from "kit/define";
export const ${n}Dialect = defineDialect({
  name: "${n}",
  numberType: "f64",
  text: (s) => "${n} " + s.focal,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }${o.inputs ? ', In: { label: "the inputs (inp)", members: {} }' : ""} },
  globals: { $: "Params"${o.inputs ? ', inp: "In"' : ""} },${o.inputs ? '\n  inputs: { object: "In", name: "inp" },' : ""}
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  state: { focal: "f64", steps: "f64" },
  frames: {},
  ports: ${o.ports},
});
`,
  [`${n}.grammar.js`]: `import { defineGrammar, name } from "kit/define";
import { ${n}Dialect } from "./${n}.dialect.js";
export const ${n} = defineGrammar(${n}Dialect, { root: "${n}", constructs: { ${n}: { opens: [name()], slots: {} } } });
`,
  [`${n}.runtime.js`]: `import { defineRuntime } from "kit/define";
import { ${n} } from "./${n}.grammar.js";
export const ${n}Runtime = defineRuntime(${n}, {
  clock: () => (${o.clock ?? "{ demand: true }"}),
  ${o.events ?? ""}
  init: () => ({ focal: 50, steps: 0 }),
  step: ${o.step},
});
`,
  [`${n}.ui.js`]: `import { defineUI } from "kit/define";
import { ${n} } from "./${n}.grammar.js";
export const ${n}UI = defineUI(${n}, {
  views: { ${o.view}: { element: "${n}-${o.view}", module: "./${n}-${o.view}.js", reads: { focal: (s) => s.focal } } },
  ${o.controls ?? ""}
});
`,
  [`${n}-${o.view}.js`]: `customElements.define("${n}-${o.view}", class extends HTMLElement { set snapshot(s) { this.textContent = String(s.reads.focal); } });
`,
});

const LENS = (clock) => files("lens", {
  clock,
  ports: `{ in: { focal: { seam: "Event<{ value: f64 }>", note: "the focal length, in mm" } }, out: { focal: { seam: "f64", from: "focal", note: "the focal length in force" } } }`,
  events: "events: { in: { focal: 8 } },",
  step: "(s, { inputs }) => ({ focal: inputs.focal.length ? inputs.focal[inputs.focal.length - 1].value : s.focal, steps: s.steps + 1 })",
  view: "bench",
  controls: `controls: { focal: { kind: "number", min: 10, max: 300, value: 50, label: "Focal length" } },`,
});
const CAMERA = () => files("camera", {
  inputs: true,
  ports: `{ in: { focal: { seam: "f64", default: 0, note: "the lens's focal length" } }, out: {} }`,
  step: "(s, { inputs }) => ({ focal: inputs.focal, steps: s.steps + 1 })",
  view: "finder",
});

async function packed(n, all, view) {
  const hashes = {};
  for (const [p, t] of Object.entries(all)) hashes[p] = await hashText(t);
  const manifest = { name: n, version: "0.1.0", kit: "0.5", description: `A ${n}: a clock fixture.`, entry: { dialect: `${n}.dialect.js`, grammar: `${n}.grammar.js`, ui: `${n}.ui.js`, runtime: `${n}.runtime.js` }, modules: [`${n}-${view}.js`], files: hashes };
  return { ...all, "wb-package.json": JSON.stringify(manifest, null, 2) + "\n" };
}

/** The two packages, as the { path: text } maps a host holds. `lensClock` is the lens runtime's clock, as text (demand by default). */
export async function stillPackages(lensClock) {
  return { lens: await packed("lens", LENS(lensClock), "bench"), camera: await packed("camera", CAMERA(), "finder") };
}

/** A glue of the lens and the camera, both views shown. `clock` is the glue's `.clock(…)` call as text ("" for none). */
export const stillGlue = (clock = '.clock("none")') => `import { workbench, page } from "kit/workbench";
import { lens } from "lens";
import { camera } from "camera";
export default () => {
  const l = lens("l");
  const c = camera("c");
  return workbench("still").part(l).part(c)
    .wire(page.out.focal, l.in.focal)
    .wire(l.out.focal, c.in.focal)
    ${clock}
    .show({ dir: "row", items: [{ share: 1, cell: l.view.bench }, { share: 1, cell: c.view.finder }] });
};
`;
