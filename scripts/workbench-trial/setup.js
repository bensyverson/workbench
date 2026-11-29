// Sets up one leg's folder:   node scripts/workbench-trial/setup.js <dir> <form>
// A leg gets task.md, rules.md, the three frozen packages, check.sh, and its form's documents under docs/ and no
// other form's: `glue` is today's kit/compose README as it is; `dialect` is the workbench language's reference and
// its semantics page. Both get the Seams section of kit/API.md and each package's generated reference. run.sh calls
// this; the tests call setupLeg.

import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync, chmodSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { readPackageDir } from "../pkg/dir.js";
import { packageReference } from "../../kit/package/index.js";
import { loadOnePackage } from "../../kit/page/host/load.js";
import { ENV } from "../lens-trial/checker/env.js";

/** The two forms a leg is run in. */
export const FORMS = Object.freeze(/** @type {const} */ (["glue", "dialect"]));
/** @typedef {typeof FORMS[number]} Form */
/** The packages a leg is given, by folder name. */
export const PACKAGES = Object.freeze(["voice", "mixer", "keys"]);
/** What a workbench file may import besides the packages, by form. */
export const MODULES = Object.freeze({ glue: Object.freeze(["kit/compose", "kit/define"]), dialect: Object.freeze(["workbench"]) });

const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
export const FROZEN = here("./fixtures/packages");
const SEAMS = "## Seams: ports, frames and inputs";

/** The Seams section of kit/API.md, as it is: from its heading to the next `## `. @param {string} [api] */
export function seamsSection(api = readFileSync(here("../../kit/API.md"), "utf8")) {
  const from = api.indexOf(`\n${SEAMS}\n`);
  if (from < 0) throw new Error(`kit/API.md has no section '${SEAMS}'`);
  const to = api.indexOf("\n## ", from + SEAMS.length);
  return `${api.slice(from + 1, to < 0 ? api.length : to).trimEnd()}\n`;
}

/**
 * The Seams section as the Dialect form reads it. The section is written for a package's author and its last bullet
 * teaches the glue (kit/compose's calls, layers); a workbench Program's reader gets a pointer to its own reference
 * there, and the one other mention of kit/compose respelled. Each target must be in the section: a change to
 * kit/API.md that moves one fails here, not silently in a leg.
 * @param {string} [seams]
 */
export function seamsForDialect(seams = seamsSection()) {
  const composing = /\n- \*\*Composing\*\* packages is a glue program's job[^\n]*\n/;
  const handles = "which a composer passes to kit/compose ([compose/README.md](compose/README.md))";
  if (!composing.test(seams) || !seams.includes(handles)) throw new Error("kit/API.md's Seams section no longer holds the two places seamsForDialect respells");
  return seams.replace(composing, "\n- **Composing** packages is a workbench Program's job: read `workbench/reference.md` when you wire parts, relate frames, rename record fields or break a cycle.\n").replace(handles, "which a workbench Program passes to its verbs (`workbench/reference.md`)");
}

/** Each package's reference, as kit/package generates it, by package name. @returns {Promise<Record<string, string>>} */
export async function packageReferences() {
  /** @type {Record<string, string>} */
  const out = {};
  for (const name of PACKAGES) {
    const r = await loadOnePackage(name, readPackageDir(join(FROZEN, name)), ENV);
    if (!r.pkg) throw new Error(`the fixture package ${name} does not load: ${r.diagnostics.map((/** @type {any} */ d) => `${d.code} ${d.message}`).join("; ")}`);
    out[name] = packageReference(/** @type {any} */ (r.pkg.loaded));
  }
  return out;
}

/** A form's documents by path under docs/, as text. @param {Form} form @returns {Promise<Record<string, string>>} */
export async function documents(form) {
  const refs = await packageReferences();
  /** @type {Record<string, string>} */
  const docs = { "kit/API-seams.md": form === "glue" ? seamsSection() : seamsForDialect() };
  for (const [name, text] of Object.entries(refs)) docs[`packages/${name}.md`] = text;
  const common = [
    "- `packages/<package>.md`: each package's outputs, inputs and frames. (How a Program of a package is written, and its views and Controls, are in that package folder's own `README.md`.)",
    "- `kit/API-seams.md`: what a seam type means: ports, frames, Events and values. It is a section of a longer document written for a package's author, so some of it is about declaring ports, not wiring them.",
  ];
  if (form === "glue") {
    docs["kit/compose/README.md"] = readFileSync(here("../../kit/compose/README.md"), "utf8");
    docs["README.md"] = ["# The documentation", "", "A workbench is written as a glue program with `kit/compose`. Your `workbench.js` imports `\"kit/compose\"` (and `\"kit/define\"`, should it need it) and the packages by name, and nothing else.", "", "- `kit/compose/README.md`: the glue program: its API, what its wires, edges, clock and layout mean, and its codes. Start here. It is long: read it a part at a time.", ...common, ""].join("\n");
  } else {
    docs["workbench/reference.md"] = readFileSync(here("./docs/dialect/reference.md"), "utf8");
    docs["workbench/semantics.md"] = readFileSync(here("./docs/dialect/semantics.md"), "utf8");
    docs["README.md"] = ["# The documentation", "", "A workbench is written as a workbench Program. Your `workbench.js` imports `\"workbench\"` and the packages by name, and nothing else.", "", "- `workbench/reference.md`: the workbench language: how a Program is written, its verbs and its own codes. Start here.", "- `workbench/semantics.md`: what its wires, edges, clock and layout mean, and the `S` codes. It is long: read it a part at a time.", ...common, ""].join("\n");
  }
  return docs;
}

/**
 * Writes a leg's folder: `dir` must not hold a leg already. Returns the files it wrote, relative to `dir`.
 * @param {string} dir @param {Form} form
 */
export async function setupLeg(dir, form) {
  if (!FORMS.includes(form)) throw new TypeError(`setup: the form is ${FORMS.join(" or ")}, not ${JSON.stringify(form)}`);
  if (existsSync(join(dir, "task.md"))) throw new Error(`setup: ${dir} already holds a leg`);
  mkdirSync(dir, { recursive: true });
  /** @type {string[]} */
  const wrote = [];
  const put = (/** @type {string} */ path, /** @type {string} */ text) => { mkdirSync(join(dir, path, ".."), { recursive: true }); writeFileSync(join(dir, path), text); wrote.push(path); };
  put("task.md", readFileSync(here("./docs/task.md"), "utf8"));
  put("rules.md", readFileSync(here("./docs/rules.md"), "utf8"));
  for (const [path, text] of Object.entries(await documents(form))) put(`docs/${path}`, text);
  for (const name of PACKAGES) { cpSync(join(FROZEN, name), join(dir, name), { recursive: true }); wrote.push(`${name}/`); }
  put("check.sh", `#!/bin/sh\n# Checks your folder (workbench.js against task.md, and the three packages as given); exits 1 on a violation. Takes no argument.\nWORKBENCH_TRIAL_LOG=${dir}/log.jsonl exec node ${here("./check.js")} --form ${form} ${dir}\n`);
  chmodSync(join(dir, "check.sh"), 0o755);
  return wrote;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, form] = process.argv.slice(2);
  if (!dir || !FORMS.includes(/** @type {Form} */ (form))) { console.error(`usage: node scripts/workbench-trial/setup.js <dir> <${FORMS.join(" | ")}>`); process.exit(2); }
  await setupLeg(dir, /** @type {Form} */ (form));
  console.log(dir);
}
