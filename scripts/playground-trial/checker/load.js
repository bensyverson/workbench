// Loading a leg folder as the workbench page loads it, and a play session on it. The checker's two processes (the main
// one and the pathological inputs' child) both use this. It decides nothing: loading and running are the kit's.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { readPackageDir, PackageDirError } from "../../pkg/dir.js";
import { loadWorkbench } from "../../../kit/core/load.js";
import { ENV, drivenSession, textControl } from "./env.js";
import { CONTROLS, OUTPUTS } from "./spec.js";

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix: string, file: string, line: number }} Diagnostic */

/** The leg folder is missing. */
export class CheckTargetError extends Error {}

/** @param {string} code @param {string} message @param {string} fix @param {string} [file] @returns {Diagnostic} */
export const t = (code, message, fix, file = "workbench.js") => ({ code, severity: "error", message, fix, file, line: 1 });

/** A host diagnostic as the checker prints it. @param {any} d @param {string} file @returns {Diagnostic} */
export const fromHost = (d, file) => ({
  code: d.code, severity: d.severity === "warning" ? "warning" : "error", message: d.message, fix: d.fix ?? "see the code's documentation",
  file: typeof d.file === "string" && d.file && !d.file.startsWith("data:") ? (typeof d.source === "string" && d.source.startsWith("package ") ? `${d.source.slice(8)}/` : "") + d.file : file, line: d.line ?? 1,
});

/** The package folders of a leg folder, by name. @param {string} dir @returns {string[]} */
export function packageFolders(dir) {
  if (!existsSync(dir)) throw new CheckTargetError(`${dir} does not exist`);
  return readdirSync(dir, { withFileTypes: true }).filter((e) => e.isDirectory() && !e.name.startsWith(".") && existsSync(join(dir, e.name, "wb-package.json"))).map((e) => e.name);
}

/**
 * The leg's workbench, loaded. `loaded` is null when there is no folder or file to load; `composed` is null when it did not build.
 * @param {string} dir @returns {Promise<{ loaded: any, diagnostics: Diagnostic[] }>}
 */
export async function loadLeg(dir) {
  const labels = packageFolders(dir);
  const gluePath = join(dir, "workbench.js");
  if (labels.length === 0) return { loaded: null, diagnostics: [t("T100", "the folder holds no package folder", "hand in a package folder (with its wb-package.json) beside workbench.js", ".")] };
  if (!existsSync(gluePath)) return { loaded: null, diagnostics: [t("T100", "there is no workbench.js", "write the workbench file as workbench.js in your folder, beside the package")] };
  /** @type {Record<string, Record<string, string | Uint8Array>>} */
  const packages = {};
  try { for (const l of labels) packages[l] = readPackageDir(join(dir, l)); } catch (e) { if (e instanceof PackageDirError) throw new CheckTargetError(e.message); throw e; }
  const w = await loadWorkbench({ packages, glue: { path: "workbench.js", text: readFileSync(gluePath, "utf8") } }, ENV);
  /** @type {Diagnostic[]} */
  const diagnostics = w.diagnostics.map((/** @type {any} */ d) => fromHost(d, "workbench.js"));
  if (!w.composed && !diagnostics.some((d) => d.severity === "error")) diagnostics.push(t("T101", "the workbench did not build", "see the diagnostics above"));
  return { loaded: w, diagnostics };
}

/**
 * A running session on a loaded leg and its playground part: the part with a text Control `source` and one `grammar`.
 * `problem` says why there is none.
 * @param {any} loaded
 * @returns {{ problem: string | null, session: any, frames: (n: number) => void, part: string, controls: Record<string, any>, send: (control: string, text: string) => any[], read: () => Record<string, any>, stopped: () => { code: string } | null }}
 */
export function openPlay(loaded) {
  const { session, frames } = drivenSession(loaded);
  frames(3);
  /** @type {any[]} */
  const list = session.page.controls();
  /** @type {Record<string, any>} */
  const controls = {};
  let part = "";
  let problem = null;
  for (const [key, name] of Object.entries(CONTROLS)) {
    const c = textControl(list, name);
    if (!c) { problem ??= `the page has no text Control named ${name}${list.some((x) => x.name === name) ? ` (there is one, of kind ${list.find((x) => x.name === name).kind})` : `; its Controls are ${list.map((x) => `${x.name} (${x.kind})`).join(", ") || "none"}`}`; continue; }
    controls[key] = c;
    part = c.part ?? part;
  }
  const send = (/** @type {string} */ control, /** @type {string} */ text) => {
    const refused = session.control(controls[control]?.name ?? control, { value: text });
    frames(3);
    return refused;
  };
  const read = () => {
    /** @type {Record<string, any>} */
    const out = {};
    for (const name of Object.keys(OUTPUTS)) { try { out[name] = session.page.run.output(part, name); } catch { out[name] = undefined; } }
    return out;
  };
  const stopped = () => session.page.run.stopped(part) ?? null;
  return { problem, session, frames, part, controls, send, read, stopped };
}
