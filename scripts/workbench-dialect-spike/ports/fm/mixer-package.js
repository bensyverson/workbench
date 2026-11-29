// SPIKE (leaf lE1NU0): a two-input mixer as a package held in memory, beside the host tests' FM voice
// (kit/page/host/test/voice-fixture.js), for the FM sketch: two voices of one package and a mixer. Not kept code.
import { hashText } from "../../../../kit/package/index.js";

const FILES = {
  "mixer.dialect.js": `import { defineDialect, exact } from "kit/define";
export const mixerDialect = defineDialect({
  name: "mixer",
  numberType: "f64",
  text: (s) => "mix " + s.mix + " at level " + s.level,
  spaces: {},
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  state: { level: "f64", mix: "f64" },
  frames: {},
  ports: {
    in: {
      a: { seam: "f64", default: 0, note: "the first channel" },
      b: { seam: "f64", default: 0, note: "the second channel" },
      level: { seam: "Event<{ value: f64 }>", note: "the master level" },
    },
    out: { mix: { seam: "f64", from: "mix", note: "the two channels summed, times the level" } },
  },
});
`,
  "mixer.grammar.js": `import { defineGrammar, name } from "kit/define";
import { mixerDialect } from "./mixer.dialect.js";
export const mixer = defineGrammar(mixerDialect, { root: "mixer", constructs: { mixer: { opens: [name()], slots: {} } } });
`,
  "mixer.runtime.js": `import { defineRuntime } from "kit/define";
import { mixer } from "./mixer.grammar.js";
export const mixerRuntime = defineRuntime(mixer, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { level: 8 } },
  init: () => ({ level: 1, mix: 0 }),
  step: (s, { inputs }) => { const level = inputs.level.length ? inputs.level[inputs.level.length - 1].value : s.level; return { level, mix: (inputs.a + inputs.b) * level }; },
});
`,
  "mixer.ui.js": `import { defineUI } from "kit/define";
import { mixer } from "./mixer.grammar.js";
export const mixerUI = defineUI(mixer, {
  views: { meter: { element: "mixer-meter", module: "./mixer-meter.js", label: "Meter", reads: { mix: (s) => s.mix } } },
  controls: { level: { kind: "number", min: 0, max: 2, value: 1, label: "Level" } },
});
`,
  "mixer-meter.js": `customElements.define("mixer-meter", class extends HTMLElement { set snapshot(s) { this.textContent = String(s.reads.mix); } });
`,
};

/** The mixer package, as the { path: text } map a host holds, its manifest hashed. */
export async function mixerPackage() {
  /** @type {Record<string, string>} */
  const files = {};
  for (const [p, t] of Object.entries(FILES)) files[p] = await hashText(t);
  const manifest = { name: "mixer", version: "0.1.0", kit: "0.5", description: "A two-channel mixer: the workbench Dialect spike's fixture.", entry: { dialect: "mixer.dialect.js", grammar: "mixer.grammar.js", ui: "mixer.ui.js", runtime: "mixer.runtime.js" }, modules: ["mixer-meter.js"], files };
  return { ...FILES, "wb-package.json": JSON.stringify(manifest, null, 2) + "\n" };
}
