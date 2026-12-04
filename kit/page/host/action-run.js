// A package's declared actions, offered to a person (leaf D8M5Go): which a loaded workbench has, what the page can hand
// one, how it runs (kit/page's runAction) and how its file reaches the viewer. Pure: the DOM is action-panel.js's, and
// every outside thing (importing a module, the Core, an artifact's `downloads`, a Blob link) is handed in.

import { elementModulePath } from "../../package/index.js";
import { textFileOf } from "../../core/text-file.js";
import { zipStored } from "../../zip/index.js";
import { runAction } from "../actions.js";

/** @typedef {{ id: string, part: string, pkg: string, name: string, gives: "file" | "edits", module: string, export: string }} ActionEntry */
/** @typedef {{ name: string, type: string, bytes: Uint8Array }} ActionFile */
/** @typedef {{ kind: "ok" | "error" | "cancelled", text: string }} ActionLine */

/**
 * Each declared action of each part of a loaded workbench, in part then declaration order. The action belongs to a
 * package's UI; a part runs it on its own record. A workbench whose packages declare none gives none, so no section.
 * @param {{ composed?: any, packages: Array<{ name: string, loaded?: any }> } | null | undefined} loaded
 * @returns {ActionEntry[]}
 */
export function actionsOf(loaded) {
  /** @type {ActionEntry[]} */
  const out = [];
  for (const part of loaded?.composed?.parts ?? []) {
    const pkg = loaded?.packages.find((p) => p.name === part.dialect);
    for (const [name, d] of Object.entries(/** @type {Record<string, any>} */ (pkg?.loaded?.ui?.actions ?? {}))) {
      out.push({ id: `${part.name}/${name}`, part: part.name, pkg: pkg?.name ?? part.dialect, name, gives: d.gives === "edits" ? "edits" : "file", module: d.module, export: d.export });
    }
  }
  return out;
}

/** What a button says: the package's name, the action's, and the part when a package is used by more than one. @param {ActionEntry} a @param {ActionEntry[]} all */
export function labelOf(a, all) {
  const shared = all.some((b) => b.pkg === a.pkg && b.name === a.name && b.part !== a.part);
  return `${a.pkg}: ${a.name}${shared ? ` (${a.part})` : ""}`;
}

/**
 * What the page can give an action: the part's record, state and params as the run holds them now, and the package's
 * data files. It cannot give the run's input log, which the action contract does not carry either.
 * @param {ActionEntry} a
 * @param {{ recordOf: (part: string) => any, page: { run: { state: (part: string) => unknown, params: (part: string) => Record<string, unknown> } } }} session
 * @param {{ packages: Array<{ name: string, loaded?: any }> }} loaded
 */
export function contextOf(a, session, loaded) {
  const pkg = loaded.packages.find((p) => p.name === a.pkg);
  return { record: session.recordOf(a.part), state: session.page.run.state(a.part), params: session.page.run.params(a.part), files: pkg?.loaded?.data ?? {} };
}

/**
 * The action's function: its module imported as the page imports an element's.
 * @param {ActionEntry} a @param {{ packages: Array<{ name: string, files?: any, urls?: Map<string, string> }> }} loaded
 * @param {(url: string) => Promise<any>} importModule
 * @returns {Promise<{ fn: (ctx: any) => unknown } | { error: string }>}
 */
export async function functionOf(a, loaded, importModule) {
  const pkg = loaded.packages.find((p) => p.name === a.pkg);
  const { path } = pkg ? elementModulePath(pkg.files, a.module) : { path: null };
  const url = path === null ? null : pkg?.urls?.get(path) ?? null;
  if (!url) return { error: `${a.module} is not a module ${a.pkg} holds` };
  let mod;
  try { mod = await importModule(url); } catch (e) { return { error: `${a.module} did not load: ${e instanceof Error ? e.message : e}` }; }
  const fn = mod?.[a.export];
  return typeof fn === "function" ? { fn } : { error: `${a.module} exports no function named ${a.export}` };
}

/** @param {number} n */
const bytesText = (n) => (n < 1024 ? `${n} bytes` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);

/** @param {string} name */
const extOf = (name) => (/\.([^./]+)$/.exec(name)?.[1] ?? "(none)");

/**
 * What a refused or failed save says. The artifact's `downloads` rejects with `{ code, message }`.
 * @param {ActionFile} file @param {any} e
 */
export function saveFailure(file, e) {
  const code = typeof e?.code === "string" ? e.code : "";
  if (code === "declined") return `${file.name} was not saved: the save was declined`;
  if (code === "rejected_extension") return `${file.name} was not saved: this page may offer only the file types the artifact's downloads allow, and .${extOf(file.name)} is not one of them`;
  if (code === "host_unavailable") return `${file.name} was not saved: this app cannot save files; open the artifact in a browser`;
  return `${file.name} was not saved${code ? ` (${code})` : ""}: ${e?.message ?? e}`;
}

/**
 * Saves a file whose extension the artifact's `downloads` refused as the one entry of a zip, which it takes. The
 * platform's refusal decides, so the kit holds no copy of its list.
 * @param {ActionFile} file @param {unknown} refusal  what saving the file itself rejected with
 * @param {NonNullable<Parameters<typeof deliver>[1]["downloads"]>} downloads
 * @returns {Promise<ActionLine>}
 */
async function deliverZipped(file, refusal, downloads) {
  const name = `${file.name}.zip`;
  let bytes;
  try { bytes = zipStored([{ name: file.name.slice(file.name.search(/[^/\\]*$/)), bytes: file.bytes }]); } catch (e) {
    return { kind: "error", text: `${saveFailure(file, refusal)}; it could not be put in a .zip: ${e instanceof Error ? e.message : e}` };
  }
  const size = bytesText(bytes.length);
  try { await downloads.save({ filename: name, data: bytes }); } catch (e) {
    if (/** @type {any} */ (e)?.code === "rejected_extension") return { kind: "error", text: `${saveFailure(file, refusal)}; a .zip holding it was refused too` };
    return { kind: "error", text: saveFailure({ name, type: "application/zip", bytes }, e) };
  }
  return { kind: "ok", text: `saved as ${name} (${size}): this page cannot save ${file.name} by itself, so it is inside the zip` };
}

/**
 * Hands a file to the viewer: an artifact's `downloads` where there is one (its sandbox blocks a plain link), inside a
 * zip if it refuses the file's extension; else a Blob link (`link`, the DOM's: a local page).
 * @param {ActionFile} file
 * @param {{ downloads: { save: (r: { filename: string, data: Uint8Array }) => Promise<unknown> } | null, link: (file: ActionFile) => void }} how
 * @returns {Promise<ActionLine>}
 */
export async function deliver(file, how) {
  const size = bytesText(file.bytes.length);
  if (how.downloads) {
    try { await how.downloads.save({ filename: file.name, data: file.bytes.slice() }); } catch (e) {
      if (/** @type {any} */ (e)?.code === "rejected_extension" && !/\.zip$/i.test(file.name)) return deliverZipped(file, e, how.downloads);
      return { kind: "error", text: saveFailure(file, e) };
    }
    return { kind: "ok", text: `saved ${file.name} (${size})` };
  }
  try { how.link(file); } catch (e) { return { kind: "error", text: `${file.name} was not downloaded: ${e instanceof Error ? e.message : e}` }; }
  return { kind: "ok", text: `downloaded ${file.name} (${size})` };
}

/**
 * Runs one action on the run as it stands and says how it ended. A file is delivered; edits land as one step of the
 * text's history by the Core's apply (the text runAction wrote, built and put in force, refused if the text moved).
 * @param {ActionEntry} a
 * @param {{
 *   core: { loaded: any, run: any, text: string | null, apply: (draft: string, from?: string, may?: () => boolean) => Promise<any> },
 *   importModule: (url: string) => Promise<any>,
 *   downloads: Parameters<typeof deliver>[1]["downloads"], link: Parameters<typeof deliver>[1]["link"],
 *   signal?: AbortSignal, onProgress?: (fraction: number) => void,
 * }} o
 * @returns {Promise<ActionLine>}
 */
export async function runDeclared(a, o) {
  const loaded = o.core.loaded;
  const session = o.core.run;
  if (!loaded || !session) return { kind: "error", text: "nothing is running, so there is no run for the action to read" };
  const got = await functionOf(a, loaded, o.importModule);
  if ("error" in got) return { kind: "error", text: `H013 ${got.error}` };
  const text = o.core.text;
  let kept = /** @type {string | null} */ (null);
  const history = a.gives === "edits" && text !== null ? { text, commit: (/** @type {string} */ t) => { kept = t; } } : undefined;
  const r = /** @type {any} */ (await runAction(got.fn, {
    ...contextOf(a, session, loaded), gives: a.gives, signal: o.signal, onProgress: o.onProgress,
    history: /** @type {any} */ (history), textFile: a.gives === "edits" ? textFileOf(loaded) : undefined,
  }));
  if (!r.ok) return "cancelled" in r ? { kind: "cancelled", text: "cancelled" } : { kind: "error", text: `${r.code} ${r.message}` };
  if ("file" in r) return deliver(r.file, o);
  if (kept === null || kept === text) return { kind: "ok", text: "the edits changed nothing" };
  // the edits were worked out by the packages' versions the action began on
  const same = () => o.core.loaded?.given === loaded.given;
  const out = await o.core.apply(kept, text ?? undefined, same);
  if (!out.ok && !same()) return { kind: "error", text: "a package changed while the action ran, so its edits are not written: run it again" };
  if (!out.ok) return { kind: "error", text: out.diagnostics.map((/** @type {any} */ d) => `${d.code} ${d.message}`).join("; ") };
  return { kind: "ok", text: `${r.edits.length} edit${r.edits.length === 1 ? "" : "s"} written to the text: one undo step` };
}
