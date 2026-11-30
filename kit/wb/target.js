// A package folder as a target, or one of its examples: its files go in as the face read them, the whole folder.

import { loadPackagesOnly } from "../page/host/load.js";
import { checkManifest, textOf, MANIFEST_PATH } from "../package/index.js";
import { BadRequest } from "./read.js";

/**
 * What a package target is made of: the folder as diagnostics name it, every file in it, and the example meant when
 * the target is one. `problems`: what the face could not read.
 * @typedef {{ package: { root: string, files: Record<string, string | Uint8Array> }, example?: string, problems?: import("../page/host/load.js").HostDiagnostic[] }} PackageSource
 */

/** @param {PackageSource} source @param {import("../page/host/load.js").LoadEnv} env */
export async function openPackage(source, env) {
  const { root, files } = source.package;
  const { manifest } = checkManifest(textOf(files[MANIFEST_PATH] ?? "") ?? "");
  const name = manifest?.name ?? /** @type {string} */ (root.split(/[\\/]/).filter(Boolean).pop() ?? root);
  const examples = manifest?.examples ?? [];
  const { example } = source;
  if (example !== undefined && manifest && !examples.includes(example)) {
    throw new BadRequest(`${example} is not one of ${name}'s examples: ${examples.join(", ") || "it lists none"}`, `give the package's folder, ${root}, or one of its examples`);
  }
  const loaded = await loadPackagesOnly({ [name]: files }, env);
  loaded.diagnostics.unshift(...(source.problems ?? []));
  return { target: example === undefined ? root : `${root}/${example}`, name, examples, example, roots: { [name]: root }, loaded };
}
