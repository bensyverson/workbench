// @ts-nocheck: the definitions here are minimal and cast loosely.
// Shared by data.test.js and data-images.test.js (no test here): the package files a data test builds, and a loader
// over the one Dialect and Grammar it is given.
import { hashText, } from "../index.js";
import { loadPackage } from "../index.js";

export const SRC = {
  "maze.dialect.js": `import { defineDialect } from "kit/define";\n`,
  "maze.grammar.js": `import { defineGrammar } from "kit/define";\nimport "./maze.dialect.js";\n`,
};
export const DATA = { "data/orders.csv": "id,qty\n1,2\n", "data/cfg.json": `{ "speed": 2 }` };

/** A package's files: `data` replaces the data files, `unlisted` are held but left out of the manifest's files. */
export async function files({ data = DATA, unlisted = [] } = {}) {
  const all = { ...SRC, ...data };
  const hashes = {};
  for (const [p, t] of Object.entries(all)) if (!unlisted.includes(p)) hashes[p] = await hashText(t);
  const manifest = { name: "maze", version: "0.1.0", kit: "0.4", entry: { dialect: "maze.dialect.js", grammar: "maze.grammar.js" }, files: hashes };
  return { ...all, "wb-package.json": JSON.stringify(manifest) };
}
export const load = async (f, d) => loadPackage(f, { kitVersion: "0.4", importModule: async (p) => (p === "maze.dialect.js" ? { d: d.dialect } : { g: d.grammar }) });
export const codes = (r) => r.diagnostics.map((x) => x.code);
