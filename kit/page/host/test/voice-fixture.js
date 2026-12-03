// @ts-nocheck: a fixture for the host's tests (it holds no test of its own; it lives here because a real package's
// files import "kit/define" bare, which kit/ refuses outside test/).
// An FM synth voice as a package held in memory: neither a game nor a founding example. Its UI declares a shared
// number Control (`depth`, 0 to 10), a shared text Control (`tag`, at most 4 characters), a Control of its own on a
// param (`cutoff`, with `to`: scoped, `<part>.cutoff` on the page) and one web view, the voice's face. A glue plays
// it twice, so each face's knob must reach its own voice only.
import { hashText } from "../../../package/index.js";

const FILES = {
  "voice.dialect.js": `import { defineDialect, exact } from "kit/define";
export const voiceDialect = defineDialect({
  name: "voice",
  numberType: "f64",
  text: (s) => "depth " + s.depth + " tag " + s.tag,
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
  state: { depth: "f64", sent: "f64", tag: "str" },
  frames: {},
  ports: {
    in: { depth: { seam: "Event<{ value: f64 }>", note: "the modulation depth" }, tag: { seam: "Event<{ value: str }>", note: "the patch's tag" } },
    out: { depth: { seam: "f64", from: "depth", note: "the depth in force" } },
  },
});
`,
  "voice.grammar.js": `import { defineGrammar, name, data } from "kit/define";
import { voiceDialect } from "./voice.dialect.js";
export const voice = defineGrammar(voiceDialect, {
  root: "voice",
  params: { slot: "param" },
  constructs: { voice: { opens: [name()], slots: { param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" } } } },
});
`,
  "voice.runtime.js": `import { defineRuntime } from "kit/define";
import { voice } from "./voice.grammar.js";
export const voiceRuntime = defineRuntime(voice, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { depth: 8, tag: 8 } },
  init: () => ({ depth: 0, sent: 0, tag: "" }),
  step: (s, { inputs }) => ({ depth: inputs.depth.length ? inputs.depth[inputs.depth.length - 1].value : s.depth, sent: s.sent + inputs.depth.length, tag: inputs.tag.length ? inputs.tag[inputs.tag.length - 1].value : s.tag }),
});
`,
  "voice.ui.js": `import { defineUI } from "kit/define";
import { voice } from "./voice.grammar.js";
export const voiceUI = defineUI(voice, {
  views: { face: { element: "voice-face", module: "./voice-face.js", label: "Face", reads: { depth: (s) => s.depth } } },
  controls: {
    depth: { kind: "number", min: 0, max: 10, value: 0, label: "Depth" },
    tag: { kind: "text", max: 4, label: "Tag" },
    cutoff: { kind: "number", min: 20, max: 2000, value: 440, to: "param.cutoff", label: "Cutoff" },
  },
});
`,
  "voice-face.js": `customElements.define("voice-face", class extends HTMLElement { set snapshot(s) { this.textContent = String(s.reads.depth); } });
`,
};

/** The voice package, as the { path: text } map a host holds, its manifest hashed. */
export async function voicePackage() {
  const files = {};
  for (const [p, t] of Object.entries(FILES)) files[p] = await hashText(t);
  const manifest = { name: "voice", version: "0.1.0", kit: "0.5", description: "An FM synth voice: a view-events fixture.", entry: { dialect: "voice.dialect.js", grammar: "voice.grammar.js", ui: "voice.ui.js", runtime: "voice.runtime.js" }, modules: ["voice-face.js"], files };
  return { ...FILES, "wb-package.json": JSON.stringify(manifest, null, 2) + "\n" };
}

/**
 * A glue that plays the voice twice, as parts `a` and `b`, each face shown. `wires` are the glue's `.wire(…)` calls,
 * as text (default: the shared depth goes to `a` only; `b`'s depth and both tags are hidden).
 * @param {string[]} [wires]
 */
export const duoGlue = (wires = [".wire(page.out.depth, a.in.depth)", ".hide(b.in.depth)", ".hide(a.in.tag)", ".hide(b.in.tag)"]) => `import { workbench, page } from "kit/workbench";
import { voice } from "voice";
export default () => {
  const a = voice("a").param("cutoff", { value: 440, min: 20, max: 2000 });
  const b = voice("b").param("cutoff", { value: 880, min: 20, max: 2000 });
  return workbench("duo").part(a).part(b)
    ${wires.join("\n    ")}
    .show({ dir: "row", items: [{ share: 1, cell: a.view.face }, { share: 1, cell: b.view.face }] });
};
`;
