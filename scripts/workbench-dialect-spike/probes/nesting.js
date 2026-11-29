// Probe 2: can a composition be a part of another composition?   node scripts/workbench-dialect-spike/probes/nesting.js
// A Virtual Camera (the frozen Lens package plus the reference camera, scripts/camera-trial) placed in a larger
// workbench whose third part, a meter, reads the film the camera offers. Section A tries it against kit/compose and
// kit/run as they stand; section B tries it with the spike's workbench Dialect. Not kept code.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../pkg/dir.js";
import { compose, isComposition } from "../../../kit/compose/index.js";
import { hashText } from "../../../kit/package/index.js";
import { loadWorkbench, loadOnePackage } from "../../../kit/page/host/load.js";
import { createSession } from "../../../kit/page/host/session.js";
import { fakeContext, frames } from "../../../kit/page/fixtures/bench.js";
import { loadWorkbenchProgram, print, ENV } from "../load.js";

const root = (/** @type {string} */ p) => fileURLToPath(new URL(`../../../${p}`, import.meta.url));
const section = (/** @type {string} */ t) => console.log(`\n=== ${t} ===`);
const errors = (/** @type {any[]} */ ds) => ds.filter((d) => d.severity === "error");

/** A package held in memory, its manifest hashed. @param {string} name @param {Record<string, string>} texts @param {object} entry */
async function memoryPackage(name, texts, entry) {
  /** @type {Record<string, string>} */
  const files = {};
  for (const [p, t] of Object.entries(texts)) files[p] = await hashText(t);
  return { ...texts, "wb-package.json": JSON.stringify({ name, version: "0.1.0", kit: "0.5", description: `${name}: a nesting probe's fixture.`, entry, files }, null, 2) + "\n" };
}

// A meter: sums the film it is wired. The consumer of the nested camera's output.
const METER = await memoryPackage("meter", {
  "meter.dialect.js": `import { defineDialect, exact } from "kit/define";
export const meterDialect = defineDialect({
  name: "meter", numberType: "f64", text: (s) => "sum " + s.sum, spaces: {},
  objects: { In: { label: "the inputs (inp)", members: {} } }, globals: { inp: "In" }, inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } }, slots: {},
  state: { sum: "f64", cells: "f64" }, frames: {},
  ports: { in: { film: { seam: "list<f64, 4096>", required: true, note: "the light each cell caught" } }, out: { sum: { seam: "f64", from: "sum", note: "the film's total light" } } },
});
`,
  "meter.grammar.js": `import { defineGrammar, name } from "kit/define";
import { meterDialect } from "./meter.dialect.js";
export const meter = defineGrammar(meterDialect, { root: "meter", constructs: { meter: { opens: [name()], slots: {} } } });
`,
  "meter.runtime.js": `import { defineRuntime } from "kit/define";
import { meter } from "./meter.grammar.js";
export const meterRuntime = defineRuntime(meter, {
  clock: () => ({ tick: 1 / 10 }),
  init: () => ({ sum: 0, cells: 0 }),
  step: (s, { inputs }) => { let sum = 0; for (const v of inputs.film) sum += v; return { sum, cells: inputs.film.length }; },
});
`,
}, { dialect: "meter.dialect.js", grammar: "meter.grammar.js", runtime: "meter.runtime.js" });

const PACKAGES = { lensbench: readPackageDir(root("scripts/camera-trial/lens/lensbench")), camera: readPackageDir(root("scripts/camera-trial/fixtures/leg/camera")), meter: METER };
const REFERENCE = readFileSync(root("scripts/camera-trial/fixtures/leg/workbench.js"), "utf8");
/** The reference glue's two parts, as its text makes them. */
const PARTS = REFERENCE.slice(REFERENCE.indexOf("  const lens ="), REFERENCE.indexOf("  return compose("));

/** Plays a loaded workbench for a second and returns the meter's state. @param {any} loaded */
function meterAfterASecond(loaded) {
  const f = frames();
  const session = createSession(loaded, { context: fakeContext(), requestFrame: f.requestFrame, onCommit: () => {}, onStage: () => {} });
  session.start();
  for (let ms = 0; ms <= 1000; ms += 50) f.tick(ms);
  return { T: session.page.run.seconds, meter: session.page.run.state("light"), layout: session.layout };
}

section("A1. kit/compose today: a composition given to .part");
{
  const glue = `import { compose, split } from "kit/compose";
import { lensbench } from "lensbench";
import { camera } from "camera";
import { meter } from "meter";
export default () => {
${PARTS}  const vcam = compose("vcam").part(lens).part(cam)
    .frame(lens.frame.mm, cam.frame.mm, { scale: 1, offset: 0 })
    .wire(lens.out.lens, cam.in.lens);
  const light = meter("light");
  return compose("studio").part(vcam).part(light).show(light);
};
`;
  const w = await loadWorkbench({ packages: PACKAGES, glue: { path: "workbench.js", text: glue } }, ENV);
  console.log(w.diagnostics.map((d) => `${d.file ?? ""}:${d.line ?? ""}: ${d.code} ${d.message}\n    fix: ${d.fix ?? ""}`).join("\n"));
  assert.ok(errors(w.diagnostics).some((d) => d.code === "S102"));
  assert.equal(w.composed, null);
}

section("A2. kit/compose today: a composition's own outputs");
{
  const c = /** @type {any} */ (compose("vcam"));
  console.log(`isComposition: ${isComposition(c)}; its keys: ${Object.keys(c).join(", ")}; c.out is ${c.out}`);
  assert.equal(c.out, undefined);
  console.log("so `vcam.out.film` throws a TypeError before kit/compose sees a call: a composition has no handles, and the composed record has no ports (its keys, from A3's build, are printed there)");
}

section("A3. what works today: flattening by hand (one composition; a JS helper adds the camera's two parts and its wire)");
{
  const glue = `import { compose, split } from "kit/compose";
import { lensbench } from "lensbench";
import { camera } from "camera";
import { meter } from "meter";
const virtualCamera = (c) => {
${PARTS}  c.part(lens).part(cam).frame(lens.frame.mm, cam.frame.mm, { scale: 1, offset: 0 }).wire(lens.out.lens, cam.in.lens);
  return { out: { film: cam.out.film }, view: { section: lens.view.section, film: cam.view.film } };
};
export default () => {
  const c = compose("studio");
  const vcam = virtualCamera(c);
  const light = meter("light");
  return c.part(light).wire(vcam.out.film, light.in.film).show(split("row", [3, 2], vcam.view.section, vcam.view.film));
};
`;
  const w = await loadWorkbench({ packages: PACKAGES, glue: { path: "workbench.js", text: glue } }, ENV);
  console.log(print(w.diagnostics) || "no diagnostics");
  assert.deepEqual(errors(w.diagnostics), []);
  console.log(`the composed record's keys: ${Object.keys(w.composed).join(", ")}; its parts: ${w.composed.parts.map((/** @type {any} */ p) => p.name).join(", ")}`);
  const r = meterAfterASecond(w);
  console.log(`after ${r.T} s the meter read ${r.meter.cells} film cells, total light ${r.meter.sum}`);
  assert.equal(r.meter.cells, 48 * 32);
  assert.ok(r.meter.sum > 0);
}

section("A4. a package that wraps a composition: may its runtime import kit/run, or another package?");
for (const specifier of ["kit/run", "kit/compose", "lensbench"]) {
  const wrap = await memoryPackage("wrap", {
    "wrap.dialect.js": `import { defineDialect, exact } from "kit/define";
export const wrapDialect = defineDialect({ name: "wrap", numberType: "f64", text: () => "", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, state: { n: "f64" } });
`,
    "wrap.grammar.js": `import { defineGrammar, name } from "kit/define";
import { wrapDialect } from "./wrap.dialect.js";
export const wrap = defineGrammar(wrapDialect, { root: "wrap", constructs: { wrap: { opens: [name()], slots: {} } } });
`,
    "wrap.runtime.js": `import { defineRuntime } from "kit/define";
import * as inner from "${specifier}";
import { wrap } from "./wrap.grammar.js";
export const wrapRuntime = defineRuntime(wrap, { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: Object.keys(inner).length }), step: (s) => s });
`,
  }, { dialect: "wrap.dialect.js", grammar: "wrap.grammar.js", runtime: "wrap.runtime.js" });
  const r = await loadOnePackage("wrap", wrap, ENV);
  console.log(`a runtime that imports "${specifier}": ${r.pkg ? "loaded" : r.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ")}`);
  assert.equal(r.pkg, null);
}

section("B1. the spike's workbench Dialect: a workbench Program as a part of another (flattened by elaborate.js)");
const FILES = {
  "workbench.js": `import { workbench } from "workbench";
export default ($) => workbench("studio")
  .clock("display")
  .part("vcam", { package: "workbench", program: "parts/vcam.js" })
  .part("light", { package: "meter", program: "parts/light.js" })
  .wire("vcam.out.film", "light.in.film")
  .show("vcam");
`,
  "parts/vcam.js": `import { workbench } from "workbench";
export default ($) => workbench("vcam")
  .part("double-gauss", { package: "lensbench", program: "parts/double-gauss.js" })
  .part("cam", { package: "camera", program: "parts/cam.js" })
  .edge("double-gauss.mm", "cam.mm", { scale: 1, offset: 0 })
  .wire("double-gauss.out.lens", "cam.in.lens")
  .offer("film", "cam.out.film")
  .split("root", "row", [3, 2], ["double-gauss.view.section", "cam.view.film"])
  .show("root");
`,
  "parts/light.js": `import { meter } from "meter";
export default ($) => meter("light");
`,
  "parts/double-gauss.js": readFileSync(fileURLToPath(new URL("../ports/camera/parts/double-gauss.js", import.meta.url)), "utf8"),
  "parts/cam.js": readFileSync(fileURLToPath(new URL("../ports/camera/parts/cam.js", import.meta.url)), "utf8"),
};
{
  const w = await loadWorkbenchProgram({ packages: PACKAGES, files: FILES });
  console.log(print(w.diagnostics) || "no diagnostics");
  assert.deepEqual(errors(w.diagnostics), []);
  console.log(`the composed record's parts: ${w.composed.parts.map((/** @type {any} */ p) => p.name).join(", ")}; wires: ${w.composed.wires.map((/** @type {any} */ x) => `${x.from} → ${x.to}`).join("; ")}`);
  const r = meterAfterASecond(w.loaded);
  console.log(`after ${r.T} s the meter read ${r.meter.cells} film cells, total light ${r.meter.sum}; the page shows the nested workbench's own layout: ${r.layout.kind} of ${r.layout.items.map((/** @type {any} */ i) => `${i.part}.${i.view}`).join(", ")}`);
  assert.equal(r.meter.cells, 48 * 32);
  assert.ok(r.meter.sum > 0);
}

section("B2. reaching inside the nested workbench, past what it offers");
{
  const w = await loadWorkbenchProgram({ packages: PACKAGES, files: { ...FILES, "workbench.js": FILES["workbench.js"].replace('"vcam.out.film"', '"vcam.out.lens"') } });
  console.log(print(errors(w.diagnostics)));
  assert.ok(errors(w.diagnostics).some((d) => d.code === "G310"));
}

section("B3. the same nested workbench twice (two cameras): the wall");
{
  const twice = FILES["workbench.js"].replace('  .part("light"', '  .part("vcam2", { package: "workbench", program: "parts/vcam2.js" })\n  .part("light"');
  const w = await loadWorkbenchProgram({ packages: PACKAGES, files: { ...FILES, "workbench.js": twice, "parts/vcam2.js": FILES["parts/vcam.js"].replace('workbench("vcam")', 'workbench("vcam2")') } });
  console.log(print(errors(w.diagnostics)));
  assert.ok(errors(w.diagnostics).some((d) => d.code === "S101"));
  console.log("a part's name is its Program's own opening name, in its own file, so a second instance of one nested workbench repeats every inner part's name: flattening needs kit/compose to take a part's name (a prefix) from the composition, not from the Program");
}
console.log("\nall assertions held");
