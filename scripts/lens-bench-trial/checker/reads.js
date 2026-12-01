// What the checker reads off a page: diagnostics in the checker's shape, what a part's views are handed, what they
// draw, an output as a number. Shared by leg.js and nothing else; it decides no code.

import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { textOf } from "../../../kit/package/index.js";
import { placedViews } from "../../../kit/page/host/view-feed.js";

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix: string, file: string, line: number }} Diagnostic */

/** @param {string} code @param {string} message @param {string} fix @param {string} [file] @returns {Diagnostic} */
export const t = (code, message, fix, file = "wb-package.json") => ({ code, severity: "error", message, fix, file, line: 1 });

/**
 * A host diagnostic as the checker prints it: its own file under `prefix` (the package folder; by default the folder
 * of the package the loader says it is about), else `file`.
 * @param {any} d @param {string} file @param {string} [prefix] @returns {Diagnostic}
 */
export const fromHost = (d, file, prefix = packagePrefix(d)) => ({ code: d.code, severity: d.severity === "warning" ? "warning" : "error", message: d.message, fix: d.fix ?? "see the code's documentation", file: typeof d.file === "string" && d.file && !d.file.startsWith("data:") ? prefix + d.file : file, line: d.line ?? 1 });

/** The folder of the package a host diagnostic is about, as a prefix; none otherwise. @param {any} d */
function packagePrefix(d) { return typeof d.source === "string" && d.source.startsWith("package ") ? `${d.source.slice("package ".length)}/` : ""; }

/** The H and N diagnostics of a session's page and run. @param {any} pg @param {string} file */
export const runDiagnostics = (pg, file) => [
  ...pg.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, fix: d.fix ?? "see kit/page's codes" }, file)),
  ...pg.run.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, message: `${d.part ? `${d.part}: ` : ""}${d.message} (at T=${d.T})`, fix: d.fix ?? "see kit/run's codes" }, file)),
];

/** The views of `part` the page's layout places. @param {any} session @param {string} [part] @returns {Array<{ part: string, view: string }>} */
export const placed = (session, part) => placedViews(session.layout).filter((v) => part === undefined || v.part === part);

/**
 * What a part's views are handed, as text to compare: the part's state, and each placed view's reads and Grips. Its
 * `grips` are each Grip a view with a frame was handed, with the view and its frame's extent.
 * @param {any} session @param {string} part
 */
export function handed(session, part) {
  const snaps = placed(session, part).map((v) => ({ view: v.view, snap: session.viewSnapshot(v.part, v.view) })).filter((x) => x.snap);
  return {
    text: JSON.stringify({ state: session.page.run.state(part), views: snaps.map((x) => ({ view: x.view, reads: x.snap.reads, grips: x.snap.grips })) }),
    views: snaps.map((x) => x.view),
    grips: snaps.flatMap((x) => (x.snap.frame?.extent ? x.snap.grips.map((/** @type {any} */ g) => ({ ...g, view: x.view, extent: x.snap.frame.extent })) : [])),
  };
}

/**
 * What each render view of `part` draws now, as markup by view name (an empty string for one that throws).
 * @param {any} session @param {any[]} views  the part's render views @param {Record<string, (snapshot: any) => unknown>} renders
 * @returns {Record<string, string>}
 */
export function drawn(session, views, renders) {
  /** @type {Record<string, string>} */
  const out = {};
  for (const v of views) {
    const snap = session.viewSnapshot(v.part, v.view);
    if (!snap || !Object.hasOwn(renders, v.key)) continue;
    try { out[v.view] = String(renders[v.key](snap)); } catch { out[v.view] = ""; }
  }
  return out;
}

/** The one package folder in a leg folder, by name. @param {string} dir */
export function packageFolders(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && !e.name.startsWith(".") && existsSync(join(dir, e.name, "wb-package.json")))
    .map((e) => e.name);
}

/** @param {Record<string, string | Uint8Array>} files @param {string} which */
export function manifestEntry(files, which) {
  try { return JSON.parse(textOf(files["wb-package.json"]) ?? "{}").entry?.[which] ?? "wb-package.json"; } catch { return "wb-package.json"; }
}

/** A number output, or why not. @param {any} run @param {string} part @param {string} name */
export function numberOutput(run, part, name) {
  try {
    const v = run.output(part, name);
    return typeof v === "number" && Number.isFinite(v) ? { value: v } : { problem: `${name} is ${JSON.stringify(v)}, not a finite number` };
  } catch (e) { return { problem: /** @type {Error} */ (e).message }; }
}

/** @param {unknown} v */
export const fmt = (v) => (typeof v === "number" ? v.toFixed(3) : "none");
