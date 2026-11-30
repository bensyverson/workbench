// Loads a target as the page loads it (kit/page/host's loadWorkbench): a workbench file and the package folders it imports.

import { listedDiagnostic } from "../core/diagnostics.js";
import { loadWorkbench, loadPackagesOnly } from "../page/host/load.js";
import { importedPackages } from "../page/host/sources.js";

/** @typedef {import("../page/host/load.js").LoadEnv} LoadEnv */

/**
 * What `open` takes: the workbench file's text and the name diagnostics give it, each package's files by the name the glue
 * imports (the files its manifest lists, as the page fetches them), and, when a package's files are to be named
 * otherwise than by that name, its folder. `problems`: what the face could not read, listed as the page lists it.
 * @typedef {{ glue: { path: string, text: string }, packages: Record<string, Record<string, string | Uint8Array>>, roots?: Record<string, string>, problems?: import("../core/types.js").ListedDiagnostic[] }} Source
 */

/** @typedef {{ target: string, roots: Record<string, string>, loaded: import("../page/host/load.js").Loaded }} Opened */

/**
 * The package folders beside a workbench file that it needs: each bare name it imports, once. `kit/…`, a path and a file that
 * does not parse name none; loading reports them.
 * @param {string} glueText @returns {string[]}
 */
export function packagesOf(glueText) {
  return [...new Set(importedPackages(glueText).filter((name) => !name.startsWith(".") && !name.includes("/")))];
}

/** @param {Source} source @param {LoadEnv} env @returns {Promise<Opened>} */
export async function open(source, env) {
  const missing = packagesOf(source.glue.text).filter((name) => !Object.hasOwn(source.packages, name));
  /** @type {import("../page/host/load.js").Loaded} */
  let loaded;
  if (missing.length) {
    // the file is not run: its import of a missing package would only say the same again, less plainly
    loaded = await loadPackagesOnly(source.packages, env);
    for (const name of missing) {
      loaded.diagnostics.push(listedDiagnostic("file", { code: "LOAD", severity: "error", message: `the workbench file imports "${name}", and there is no package folder ${name} beside it`, fix: `put the package's folder, with its wb-package.json, beside the workbench file as ${name}/` }));
    }
  } else loaded = await loadWorkbench({ packages: source.packages, glue: source.glue }, env);
  loaded.diagnostics.unshift(...(source.problems ?? []));
  return { target: source.glue.path, roots: source.roots ?? {}, loaded };
}
