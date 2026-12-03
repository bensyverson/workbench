// The command a fix gives to rehash a package. Its reader's package is anywhere, so the kit's tool is named by its
// whole path where the kit is on disk; in a page there is no such path.

const TOOL = "scripts/pkg/hash.js";

/** The tool's path: a blob or data URL, as a page may load the kit by, is no base to resolve against. */
function toolPath() {
  if (!import.meta.url.startsWith("file:")) return `<kit>/${TOOL}`;
  const path = decodeURIComponent(new URL(`../../${TOOL}`, import.meta.url).pathname);
  return /^[\w./-]+$/.test(path) ? path : `'${path.replaceAll("'", `'\\''`)}'`;
}

/** `node <the kit's hash.js> <dir>`. */
export const REHASH = `node ${toolPath()} <dir>`;
