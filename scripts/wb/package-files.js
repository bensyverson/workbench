// A package folder read as the page fetches it (kit/page/host's fetchPackage: the manifest, then each file it lists,
// and no other), with the disk answering as the dev server does (scripts/serve): a link is followed while its file is
// under the folder served, and a link that leaves it is not served.

import { readFile, realpath, stat } from "node:fs/promises";
import { realpathSync } from "node:fs";
import { sep } from "node:path";
import { fileURLToPath } from "node:url";
import { fetchPackage } from "../../kit/page/host/sources.js";

/** @param {string} root  a real path @param {string} path  a real path */
const under = (root, path) => path === root || path.startsWith(root.endsWith(sep) ? root : `${root}${sep}`);

/**
 * The folder the page's server would serve for a glue: the kit's repository, which scripts/serve serves unless told
 * otherwise, for a glue in it; else the glue's own folder, the least that serves it with its packages.
 * @param {string} glueDir @returns {string}  a real path
 */
export function servedRoot(glueDir) {
  // native, as readListed's realpath is: it gives each name as the disk has it, whatever letter case was typed
  const kit = realpathSync.native(fileURLToPath(new URL("../../", import.meta.url)));
  const dir = realpathSync.native(glueDir);
  return under(kit, dir) ? kit : dir;
}

/** @param {string} dir  the package's folder @param {string} root  servedRoot's */
export function readListed(dir, root) {
  /** @param {string} path */
  const answer = async (path) => {
    const real = await realpath(path).catch(() => null);
    const info = real === null ? null : await stat(real);
    if (real === null || !info?.isFile()) throw new Error("no such file");
    if (!under(root, real)) throw new Error(`a link that leaves ${root}, which the page's server does not serve`);
    const bytes = new Uint8Array(await readFile(real));
    return /** @type {Response} */ (/** @type {unknown} */ ({ ok: true, arrayBuffer: async () => bytes.buffer }));
  };
  return fetchPackage(dir, answer);
}
