// The render-view fixture (examples/render: pins and tag, neither a founding example) for Node tests, with a way to
// plant a fault in a package file. It lives beside test/, not in it, since every file under a test/ folder runs as a
// test, and it reads no files itself (code under kit/ imports no Node built-in): a test reads the folders with
// scripts/pkg/dir.js and hands the files in.

import { hashText, MANIFEST_PATH } from "../../../package/index.js";

/** The fixture's package folders and its glue, under examples/render. */
export const RENDER_FIXTURE = Object.freeze({ dir: "examples/render", packages: Object.freeze(["pins", "tag"]), glue: "workbench.js" });

/**
 * A package's files with one file's text changed and the manifest's hash of it written again, as
 * `node scripts/pkg/hash.js` would: a planted fault loads as a real package does.
 * @param {Record<string, string | Uint8Array>} files @param {string} path @param {(text: string) => string} change
 * @returns {Promise<Record<string, string | Uint8Array>>}
 */
export async function plant(files, path, change) {
  const was = files[path];
  if (typeof was !== "string") throw new Error(`${path} is not a text file of the package`);
  const text = change(was);
  if (text === was) throw new Error(`the fault changed nothing in ${path}`);
  const manifest = JSON.parse(String(files[MANIFEST_PATH]));
  manifest.files[path] = await hashText(text);
  return { ...files, [path]: text, [MANIFEST_PATH]: `${JSON.stringify(manifest, null, 2)}\n` };
}
