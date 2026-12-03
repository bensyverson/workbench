// A kiln's firing schedule, which is not a game: params, stages given as literal arguments, a Control with `to` that
// has an input and ones that have none (a param's and an argument's), and a value output to wire into a param.

import { hashText, MANIFEST_PATH } from "../../../kit/package/index.js";

export const GLUE = `import { workbench } from "kit/workbench";
import { kiln } from "kiln";

export default () => {
  const k = kiln("k")
    .param("ramp", { value: 2, min: 1, max: 8 })
    .param("fuel", { value: "gas", options: ["gas", "wood"] })
    .param("vent", { value: false })
    .stage({ deg: 100 })
    .stage({ deg: 200 });
  return workbench("firing").part(k).show(k);
};
`;

const KILN = {
  "kiln.dialect.js": `import { defineDialect, exact } from "kit/define";

export const kilnDialect = defineDialect({
  name: "kiln",
  numberType: "f64",
  text: (s) => \`total \${s.total}\`,
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  params: { object: "Params", name: "$" },
  environment(program) {
    const members = {};
    for (const [n, d] of Object.entries(program.params ?? {})) members[n] = typeof d.value === "number" ? "f64" : typeof d.value === "boolean" ? "bool" : "str";
    return { objects: { Params: { members } } };
  },
  state: { ramp: "f64", fuel: "str", vent: "bool", total: "f64", heard: "f64", steps: "f64" },
  ports: {
    in: { ramp: { seam: "Event<{ value: f64 }>", note: "a ramp asked for" } },
    out: { hot: { seam: "f64", from: "total", note: "the sum of the stages" } },
  },
});
`,
  "kiln.grammar.js": `import { defineGrammar, name, data, oneOf } from "kit/define";
import { kilnDialect } from "./kiln.dialect.js";

export const kiln = defineGrammar(kilnDialect, {
  root: "kiln",
  params: { slot: "param" },
  constructs: { kiln: { opens: [name()], slots: {
    param: { kind: "decl", args: [name("param"), data({ value: oneOf("number", "string", "boolean"), "min?": "number", "max?": "number", "options?": "string[]" })], as: "params" },
    stage: { kind: "decl", args: [data({ deg: data("number", { min: 0, max: 1300, whole: true }) })] },
    curve: { kind: "decl", args: [data("number[]")] },
  } } },
});
`,
  "kiln.ui.js": `import { defineUI } from "kit/define";
import { kiln } from "./kiln.grammar.js";

export const kilnUI = defineUI(kiln, {
  controls: {
    ramp: { kind: "number", min: 0, max: 10, value: 2, to: "param.ramp", label: "Ramp" },
    rate: { kind: "number", min: 0, max: 10, value: 2, step: 0.5, to: "param.ramp", label: "Rate" },
    first: { kind: "number", min: 0, max: 1300, value: 100, to: "arg.k.stage#0:0.deg", label: "First stage" },
  },
});
`,
  "kiln.runtime.js": `import { defineRuntime } from "kit/define";
import { kiln } from "./kiln.grammar.js";

const sum = (record) => record.stage.reduce((n, s) => n + s.deg, 0) + (record.curve ?? []).flat().reduce((n, d) => n + d, 0);
const read = (s, params, record) => ({ ...s, ramp: params.ramp ?? 0, fuel: params.fuel ?? "", vent: params.vent ?? false, total: sum(record) });

export const kilnRuntime = defineRuntime(kiln, {
  clock: () => ({ tick: 1 / 8 }),
  events: { in: { ramp: 40 } },
  init: (record, { params }) => {
    if (params.ramp > 4 && record.stage[0].deg > 1000) throw new Error("too hot to ramp so fast");
    return read({ heard: 0, steps: 0 }, params, record);
  },
  step: (s, { inputs, params, record }) => read({ ...s, heard: inputs.ramp.reduce((_, r) => r.value, s.heard), steps: s.steps + 1 }, params, record),
});
`,
};

/**
 * The composition's source as `open` takes it. `controls`: more of the UI's Controls, as its text.
 * @param {{ glue?: string, controls?: string }} [change]
 */
export async function kiln(change = {}) {
  const [dialect, grammar, ui, runtime] = Object.keys(KILN);
  const modules = { ...KILN, [ui]: KILN["kiln.ui.js"].replace("  controls: {\n", `  controls: {\n${change.controls ?? ""}`) };
  const files = Object.fromEntries(await Promise.all(Object.entries(modules).map(async ([path, text]) => [path, await hashText(text)])));
  const manifest = JSON.stringify({ name: "kiln", version: "0.1.0", kit: "0.5", entry: { dialect, grammar, ui, runtime }, files }, null, 2);
  return { glue: { path: "firing.js", text: change.glue ?? GLUE }, packages: { kiln: { ...modules, [MANIFEST_PATH]: manifest } } };
}
