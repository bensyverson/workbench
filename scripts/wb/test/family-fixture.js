// A holder with a `to` port family, which is not a game: `ringer` holds an instrument's Program and, four times a
// second, sends its `note` input a pitch; `bell` sounds it and offers its pitch as a value output.

import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { hashText, MANIFEST_PATH } from "../../../kit/package/index.js";

export const GLUE = `import { workbench } from "kit/workbench";
import { bell } from "bell";
import { ringer } from "ringer";

export default () => {
  const low = bell("low").voice("soft");
  const peal = ringer("peal").instrument(low).hit({ play: low.in.note, pitch: 60 }).hit({ play: low.in.note, pitch: 67 });
  return workbench("chime").part(low).part(peal).wireEach(peal.out.play).show(peal);
};
`;

const BELL = {
  "bell.dialect.js": `import { defineDialect, exact } from "kit/define";

export const bellDialect = defineDialect({
  name: "bell",
  numberType: "f64",
  text: (s) => \`pitch \${s.pitch}\\nnotes \${s.notes}\`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { pitch: "f64", notes: "f64" },
  ports: {
    in: { note: { seam: "Event<{ pitch: f64 }>", note: "a note to sound" } },
    out: { pitch: { seam: "f64", from: "pitch", note: "the last pitch" } },
  },
});
`,
  "bell.grammar.js": `import { defineGrammar, name } from "kit/define";
import { bellDialect } from "./bell.dialect.js";

export const bell = defineGrammar(bellDialect, { root: "bell", constructs: { bell: { opens: [name()], slots: { voice: { kind: "decl", args: [name("voice")] } } } } });
`,
  "bell.runtime.js": `import { defineRuntime } from "kit/define";
import { bell } from "./bell.grammar.js";

export const bellRuntime = defineRuntime(bell, {
  clock: () => ({ tick: 1 / 8 }),
  events: { in: { note: 8 } },
  init: () => ({ pitch: 0, notes: 0 }),
  step: (s, { inputs }) => ({ pitch: inputs.note.length ? inputs.note[inputs.note.length - 1].pitch : s.pitch, notes: s.notes + inputs.note.length }),
});
`,
};

const RINGER = {
  "ringer.dialect.js": `import { defineDialect } from "kit/define";

export const ringerDialect = defineDialect({
  name: "ringer",
  state: { beat: "f64" },
  text: (s) => \`beat \${s.beat}\`,
  ports: { out: { play: { to: "instrument", note: "what the hits tell the instrument" } } },
});
`,
  "ringer.grammar.js": `import { defineGrammar, name, data, program, handle } from "kit/define";
import { ringerDialect } from "./ringer.dialect.js";

export const ringer = defineGrammar(ringerDialect, {
  root: "ringer",
  constructs: {
    ringer: {
      opens: [name()],
      slots: {
        instrument: { kind: "decl", args: [program("instrument")], required: true },
        hit: { kind: "decl", args: [data({ play: handle("in", { of: "instrument", kind: "event" }), pitch: "number" })], required: true },
      },
    },
  },
});
`,
  "ringer.runtime.js": `import { defineRuntime } from "kit/define";
import { ringer } from "./ringer.grammar.js";

export const ringerRuntime = defineRuntime(ringer, {
  clock: () => ({ tick: 1 / 4 }),
  events: { out: { play: 1 } },
  init: () => ({ beat: 0 }),
  step: (s, { record, events }) => {
    const { play, pitch } = record.hit[s.beat % record.hit.length];
    events.play[\`\${play.part}.\${play.name}\`].push({ pitch });
    return { beat: s.beat + 1 };
  },
});
`,
};

/** @param {string} name @param {Record<string, string>} modules @returns {Promise<Record<string, string>>} */
async function packaged(name, modules) {
  const [dialect, grammar, runtime] = Object.keys(modules);
  const files = Object.fromEntries(await Promise.all(Object.entries(modules).map(async ([path, text]) => [path, await hashText(text)])));
  return { ...modules, [MANIFEST_PATH]: JSON.stringify({ name, version: "0.1.0", kit: "0.5", entry: { dialect, grammar, runtime }, files }, null, 2) };
}

/** The composition's source as `open` takes it. */
export async function chime() {
  return { glue: { path: "chime.js", text: GLUE }, packages: { bell: await packaged("bell", BELL), ringer: await packaged("ringer", RINGER) } };
}

/** The composition written into a new temporary folder. @returns {Promise<string>} the folder */
export async function chimeDir() {
  const source = await chime();
  const dir = mkdtempSync(join(tmpdir(), "wb-chime-"));
  writeFileSync(join(dir, source.glue.path), source.glue.text);
  for (const [name, files] of Object.entries(source.packages)) {
    for (const [path, content] of Object.entries(files)) {
      mkdirSync(dirname(join(dir, name, path)), { recursive: true });
      writeFileSync(join(dir, name, path), content);
    }
  }
  return dir;
}
