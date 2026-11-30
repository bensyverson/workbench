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
 * A diagnostic's file as the page lists it: the text's name for the text's own module and for a diagnostic with no
 * file, a package module's name (moduleNamed), else the file as it came.
 * @param {Pick<Loaded, "packages" | "program" | "sourceName" | "textUrls">} loaded @param {unknown} file @returns {string}
 */
export const listedFile = (loaded, file) => (!file || loaded.textUrls.has(String(file)) ? loaded.sourceName : moduleNamed(loaded, file) ?? String(file));

/**
 * The file a load's text is: kit/page's write-back writes the calls made in it and no other.
 * @param {Pick<Loaded, "packages" | "program" | "sourceName" | "textUrls">} loaded @returns {import("../writeback.js").TextFile}
 */
export const textFileOf = (loaded) => ({ name: loaded.sourceName, urls: loaded.textUrls, nameOf: (url) => moduleNamed(loaded, url) });
