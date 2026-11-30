// Which file a module URL is, as a loaded workbench knows it: the Program's text (each text built is imported from a
// URL of its own, `textUrls`) or a package's module. A site's `file` (kit/define) is such a URL; this names it for a
// person, and tells kit/page's write-back which calls the text holds.

/** @import { Loaded } from "./load.js" */

/**
 * A package module's URL as a person names it: its path in a load of that package's own example, `<package>/<path>`
 * otherwise; undefined for a URL that is no package's module.
 * @param {Pick<Loaded, "packages" | "program">} loaded @param {unknown} url @returns {string | undefined}
 */
export function moduleNamed(loaded, url) {
  for (const p of loaded.packages) {
    for (const [path, u] of p.urls) if (u === url) return loaded.program?.kind === "preset" && loaded.program.package === p.name ? path : `${p.label}/${path}`;
  }
  return undefined;
}

/**
 * Whether a diagnostic's file is a module of the workbench: the text (by a URL it was imported from, or its name), or
 * a package's. None given counts as one. The empty file is a stack that gave no place, and any other URL is the
 * host's or the engine's: WebKit drops the frame of a concise arrow's last call, which then is placed in its caller's.
 * @param {Pick<Loaded, "packages" | "program" | "sourceName" | "textUrls">} loaded @param {unknown} file
 */
const ofWorkbench = (loaded, file) => file === undefined || file === loaded.sourceName || loaded.textUrls.has(String(file)) || moduleNamed(loaded, file) !== undefined;

/**
 * A diagnostic's file as the page lists it: a package module's name (moduleNamed), else the text's name.
 * @param {Pick<Loaded, "packages" | "program" | "sourceName" | "textUrls">} loaded @param {unknown} file @returns {string}
 */
export const listedFile = (loaded, file) => moduleNamed(loaded, file) ?? loaded.sourceName;

/**
 * A diagnostic placed as the page lists it: its file named (listedFile), and its line kept only when its file is a
 * module of the workbench, since another file's line names nothing in the text.
 * @template {{ file?: unknown, loc?: unknown, line?: unknown }} D
 * @param {Pick<Loaded, "packages" | "program" | "sourceName" | "textUrls">} loaded @param {D} d
 */
export const listedAt = (loaded, d) => ({ ...d, file: listedFile(loaded, d.file), ...(ofWorkbench(loaded, d.file) ? {} : { loc: undefined, line: undefined }) });

/**
 * The file a load's text is: kit/page's write-back writes the calls made in it and no other.
 * @param {Pick<Loaded, "packages" | "program" | "sourceName" | "textUrls">} loaded @returns {import("../page/writeback.js").TextFile}
 */
export const textFileOf = (loaded) => ({ name: loaded.sourceName, urls: loaded.textUrls, nameOf: (url) => moduleNamed(loaded, url) });
