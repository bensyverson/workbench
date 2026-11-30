// A package folder as a target, or one of its examples: its files go in as the face read them, the whole folder.

import { loadPackagesOnly, loadPreset } from "../core/load.js";
import { checkManifest, textOf, MANIFEST_PATH } from "../package/index.js";
import { open } from "./open.js";
import { BadRequest } from "./read.js";

/**
 * What a package target is made of: the folder as diagnostics name it, every file in it, and the example meant when
 * the target is one. `problems`: what the face could not read.
 * @typedef {{ package: { root: string, files: Record<string, string | Uint8Array> }, example?: string, problems?: import("../core/types.js").ListedDiagnostic[] }} PackageSource
 */

/** @param {PackageSource} source @param {import("../core/load.js").LoadEnv} env */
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

/**
 * Any target, loaded: a workbench file with its packages, a package folder, or one of its examples. `program`: it is
 * composed (a workbench file, or an example of a package with a runtime); a folder, and an example of a package with no
 * runtime, are the package alone. `built`: there is something to read.
 * @param {import("./open.js").Source | PackageSource} source @param {import("../core/load.js").LoadEnv} env
 */
export async function openTarget(source, env) {
  const glue = "glue" in source;
  const opened = glue ? await open(source, env) : await openPackage(source, env);
  const example = glue ? undefined : /** @type {Awaited<ReturnType<typeof openPackage>>} */ (opened).example;
  const { target, roots } = opened;
  let loaded = opened.loaded;
  // an example of a package with no runtime has no composition: the package stands for it
  if (example !== undefined && loaded.packages[0]?.loaded.runtime) {
    const pkg = loaded.packages[0];
    loaded = await loadPreset({ packages: { [pkg.label]: pkg.files }, package: pkg.name, example }, env);
  }
  const program = glue || (example !== undefined && Boolean(loaded.packages[0]?.loaded.runtime));
  const built = program ? Boolean(loaded.composed) : loaded.packages.length > 0 && !loaded.diagnostics.some((d) => d.severity === "error");
  return { target, roots, loaded, program, built };
}
