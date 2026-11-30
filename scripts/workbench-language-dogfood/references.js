// A composing leg's package references: `node references.js <studio | press>` prints them. Each has a part written by
// hand (about/<package>.md: what the package is, how a Program of it is written, and what its views draw) and a part
// generated from the package's own declarations: ports and frames by kit/package's packageReference, and its views,
// Controls and clock, which that generator does not print yet.

import { registerHooks } from "node:module";
import { readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { TASKS } from "./tasks.js";
import { packageReference } from "../../kit/package/index.js";
import { clockOf } from "../../kit/define/runtime.js";

const DEFINE = new URL("../../kit/define/index.js", import.meta.url).href;

/** The packages taken as they are from the holder dogfood; the rest are in packages/. */
const AS_THEY_ARE = ["tone", "drums"];

/** @param {string} name @returns {Promise<{ dialect: any, runtime: any, ui: any }>} */
async function load(name) {
  const hook = registerHooks({ resolve: (specifier, context, next) => (specifier === "kit/define" ? { url: DEFINE, shortCircuit: true } : next(specifier, context)) });
  try {
    if (!AS_THEY_ARE.includes(name)) return await import(`./packages/${name}/index.js`);
    const at = `../holder-dogfood/built/packages/${name}/${name}`;
    const { [`${name}Dialect`]: dialect } = await import(`${at}.dialect.js`);
    const { [`${name}Runtime`]: runtime } = await import(`${at}.runtime.js`);
    return { dialect, runtime, ui: null };
  } finally { hook.deregister(); }
}

/** @param {any} ui */
const viewLines = (ui) => {
  const views = Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {}));
  if (!views.length) return ["No views."];
  return views.map(([n, v]) => `- \`${n}\` ("${v.label ?? n}"), ${v.frame ? `drawn in the frame \`${v.frame}\`` : "drawn in no frame"}`);
};

/** @param {any} ui */
const controlLines = (ui) => {
  const controls = Object.entries(/** @type {Record<string, any>} */ (ui?.controls ?? {}));
  if (!controls.length) return ["No Controls."];
  return controls.map(([n, c]) => `- Control \`${n}\`: ${c.kind}, "${c.label ?? n}"${c.decl.min !== undefined ? `, min ${c.decl.min}, max ${c.decl.max}` : ""}; it plays the input \`${c.input}\``);
};

/** @param {any} runtime */
const clockLine = (runtime) => {
  const read = clockOf(runtime, {});
  if (!read.ok) return "Its clock depends on the Program.";
  return read.clock.kind === "demand" ? "Its clock steps only on demand: when something arrives." : "Its clock ticks: it steps on its own, several times a second.";
};

/** @param {string} name @returns {Promise<string>} one package's reference, as a leg reads it */
export async function reference(name) {
  const { dialect, runtime, ui } = await load(name);
  const about = readFileSync(fileURLToPath(new URL(`about/${name}.md`, import.meta.url)), "utf8").trim();
  const seams = packageReference({ name, version: "0.1.0", dialect, runtime }).split("\n").slice(2).join("\n").replace(/^## /gm, "### ").trim();
  return [`# ${name} 0.1.0`, "## Written by hand", about, "## Generated from the package", seams, "### Views", viewLines(ui).join("\n"), "### Controls", controlLines(ui).join("\n"), "### Clock", clockLine(runtime)].join("\n\n") + "\n";
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const task = TASKS[/** @type {keyof typeof TASKS} */ (process.argv[2])];
  if (!task?.packages.length) { console.error("usage: node references.js <studio | press>"); process.exitCode = 2; }
  else for (const p of task.packages) console.log(await reference(p));
}
