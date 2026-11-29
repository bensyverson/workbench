// @ts-nocheck: a fixture for the host's tests (it holds no test of its own; it lives here because a real package's
// files import "kit/define" bare, which kit/ refuses outside test/).
// A kiln as a package held in memory, for the tests of the tile panels and their sweeps (ui-eval.js, session.sweep):
// neither a game nor a founding example. It warms at the param `heat` (degrees a second) up to its cap, and its UI
// declares one of each tile component (row, stat, check, table, plot, text, runs) and two annotations. It has no
// picture of any kind: no view, no stage, no Draw port. It goes when the tiles do.
import { hashText } from "../../../package/index.js";

const FILES = {
  "kiln.dialect.js": `import { defineDialect, exact, list, struct } from "kit/define";
export const kilnDialect = defineDialect({
  name: "kiln",
  numberType: "f64",
  text: (s) => "kiln at " + s.temp.toFixed(1) + " of " + s.cap,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }, Math: { label: "Math", members: { max: { fn: { params: ["f64", "f64"], returns: "f64" } } } } },
  globals: { $: "Params", Math: "Math" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: { t: "f64", temp: "f64", cap: "f64", zones: list(struct({ name: "str", temp: "f64" }), 8) },
});
`,
  "kiln.grammar.js": `import { defineGrammar, name, data } from "kit/define";
import { kilnDialect } from "./kiln.dialect.js";
export const kiln = defineGrammar(kilnDialect, {
  root: "kiln",
  params: { slot: "param" },
  constructs: {
    kiln: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        cap: { kind: "decl", args: [data("number", { min: 1, max: 2000 })], once: true, required: true },
        zone: { kind: "decl", args: [name("zone"), data({ share: data("number", { min: 0, max: 1 }) })], as: "zones" },
      },
    },
  },
});
`,
  "kiln.runtime.js": `import { defineRuntime } from "kit/define";
import { kiln } from "./kiln.grammar.js";
const zonesOf = (record, temp) => Object.entries(record.zones ?? {}).map(([name, z]) => ({ name, temp: temp * z.share }));
export const kilnRuntime = defineRuntime(kiln, {
  clock: () => ({ tick: 1 / 30 }),
  init: (record) => ({ t: 0, temp: 0, cap: record.cap, zones: zonesOf(record, 0) }),
  step(s, { dt, record, params }) {
    const temp = Math.min(s.cap, s.temp + (params.heat ?? 0) * dt);
    return { t: s.t + dt, temp, cap: s.cap, zones: zonesOf(record, temp) };
  },
});
`,
  "kiln.ui.js": `import { defineUI } from "kit/define";
import { kiln } from "./kiln.grammar.js";
export const kilnUI = defineUI(kiln, {
  tiles: {
    health: {
      title: "Health",
      place: { splitRight: "stage", size: 0.3 },
      body: [
        { kind: "row", items: [
          { kind: "stat", label: "temp", value: (s) => s.temp, badIf: (s) => s.temp >= s.cap },
          { kind: "stat", label: "time", value: "t", unit: "s" },
        ] },
        { kind: "check", label: "under the cap", expect: (s) => s.temp < s.cap },
        { kind: "table", label: "Zones", rows: "zones", limit: 8, columns: ["name", "temp", { label: "share", value: (row, s) => row.temp / Math.max(1, s.temp) }] },
        { kind: "plot", label: "temp", y: (s) => s.temp, window: 10 },
      ],
    },
    sweep: {
      title: "Heat sweep",
      place: { tabWith: "health" },
      body: [
        { kind: "text", value: "The temperature after five seconds, by **heat**." },
        { kind: "runs", label: "temp by heat", param: "heat", from: 0, to: 400, steps: 9, seconds: 5, y: (s) => s.temp },
      ],
    },
  },
  annotate: {
    traces: { t: { note: "seconds since start" } },
    params: { heat: { badge: (s, $) => ($.heat > 300 ? "hot" : null) }, "*": { tone: "dim" } },
  },
});
`,
  "examples/firing.js": `import { kiln } from "../kiln.grammar.js";

export default ($) => kiln("firing")
  .param("heat", { value: 60, min: 0, max: 400 })
  .param("draft", { value: 0, min: -100, max: 100 })
  .cap(1200)
  .zone("top", { share: 0.6 })
  .zone("floor", { share: 0.4 });
`,
};

/** The kiln package, as the { path: text } map a host holds, its manifest hashed. Its one example is `examples/firing.js`, a part named `firing`. */
export async function kilnPackage() {
  const files = {};
  for (const [p, t] of Object.entries(FILES)) files[p] = await hashText(t);
  const manifest = { name: "kiln", version: "0.1.0", kit: "0.5", description: "A kiln that warms to its cap: a tile-panel fixture.", entry: { dialect: "kiln.dialect.js", grammar: "kiln.grammar.js", ui: "kiln.ui.js", runtime: "kiln.runtime.js" }, examples: ["examples/firing.js"], files };
  return { ...FILES, "wb-package.json": JSON.stringify(manifest, null, 2) + "\n" };
}
