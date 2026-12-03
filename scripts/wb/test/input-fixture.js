// A notepad, which is not a game and has no clock: it holds the last line typed into its text Control, counts the pokes
// its unwired Event input is sent, takes a ratio from a keyed Control, and has a value input and a Control no wire takes.

import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { hashText, MANIFEST_PATH } from "../../../kit/package/index.js";

export const GLUE = `import { workbench, page } from "kit/workbench";
import { pad } from "pad";

export default () => {
  const notes = pad("notes");
  return workbench("desk").part(notes)
    .wire(page.out.say, notes.in.say)
    .wire(page.out.ratio, notes.in.ratio)
    .clock("none").show(notes);
};
`;

const PAD = {
  "pad.dialect.js": `import { defineDialect, exact } from "kit/define";

export const padDialect = defineDialect({
  name: "pad",
  numberType: "f64",
  text: (s) => \`said \${s.said}\`,
  targets: { js: { accepts: "*", compare: exact() } },
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  inputs: { object: "In", name: "inp" },
  state: { said: "str", pokes: "f64", ratio: "f64", flag: "bool" },
  ports: {
    in: {
      say: { seam: "Event<{ value: str }>", note: "a line typed" },
      poke: { seam: "Event<{ by: f64 }>", note: "a poke, counted by its size" },
      ratio: { seam: "Event<{ key: str, value: f64 }>", note: "a ratio, by key" },
      flag: { seam: "Event<{ value: bool }>", note: "a switch" },
      level: { seam: "f64", default: 0, note: "a level read as a value" },
    },
    out: { said: { seam: "str", from: "said", note: "the last line" } },
  },
});
`,
  "pad.grammar.js": `import { defineGrammar, name } from "kit/define";
import { padDialect } from "./pad.dialect.js";

export const pad = defineGrammar(padDialect, { root: "pad", constructs: { pad: { opens: [name()], slots: {} } } });
`,
  "pad.ui.js": `import { defineUI } from "kit/define";
import { pad } from "./pad.grammar.js";

export const padUI = defineUI(pad, {
  views: { sheet: { render: "./sheet.view.js", label: "Sheet" } },
  controls: {
    say: { kind: "text", value: "", max: 8, label: "Say" },
    ratio: { kind: "number", min: 0, max: 4, value: 1, label: "Ratio", each: () => [{ key: "a" }, { key: "b", max: 2 }] },
    flag: { kind: "toggle", value: false, label: "Flag" },
  },
});
`,
  "sheet.view.js": `export function render(snapshot) {
  return "<p>" + snapshot.state.pokes + "</p>";
}
`,
  "pad.runtime.js": `import { defineRuntime } from "kit/define";
import { pad } from "./pad.grammar.js";

export const padRuntime = defineRuntime(pad, {
  clock: () => ({ demand: true }),
  events: { in: { say: 4, poke: 4, ratio: 4, flag: 4 } },
  init: () => ({ said: "", pokes: 0, ratio: 0, flag: false }),
  step: (s, { inputs }) => ({
    said: inputs.say.reduce((_, r) => r.value, s.said),
    pokes: inputs.poke.reduce((n, r) => n * 10 + r.by, s.pokes),
    ratio: inputs.ratio.reduce((_, r) => r.value, s.ratio),
    flag: inputs.flag.reduce((_, r) => r.value, s.flag),
  }),
});
`,
};

/** The composition's source as `open` takes it. @param {{ glue?: string }} [change] */
export async function desk(change = {}) {
  const [dialect, grammar, ui, view, runtime] = Object.keys(PAD);
  const files = Object.fromEntries(await Promise.all(Object.entries(PAD).map(async ([path, text]) => [path, await hashText(text)])));
  const manifest = JSON.stringify({ name: "pad", version: "0.1.0", kit: "0.5", entry: { dialect, grammar, ui, runtime }, modules: [view], files }, null, 2);
  return { glue: { path: "desk.js", text: change.glue ?? GLUE }, packages: { pad: { ...PAD, [MANIFEST_PATH]: manifest } } };
}

/** The composition written into a new temporary folder: `desk.js` and its package folder. @returns {Promise<string>} the folder */
export async function deskDir() {
  const source = await desk();
  const dir = mkdtempSync(join(tmpdir(), "wb-desk-"));
  writeFileSync(join(dir, source.glue.path), source.glue.text);
  for (const [name, files] of Object.entries(source.packages)) {
    for (const [path, content] of Object.entries(files)) {
      mkdirSync(dirname(join(dir, name, path)), { recursive: true });
      writeFileSync(join(dir, name, path), content);
    }
  }
  return dir;
}
