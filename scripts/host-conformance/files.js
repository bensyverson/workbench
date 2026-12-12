// A page as a URL the browser can load: HTML text goes to a temp file under a fresh folder, removed by `cleanup`.

import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/**
 * @param {import("./types.js").PageSource} page
 * @returns {{ url: string, cleanup: () => void }}
 */
export function materialize(page) {
  if ("url" in page) return { url: page.url, cleanup: () => {} };
  const dir = mkdtempSync(join(tmpdir(), "host-conformance-page-"));
  const file = join(dir, "page.html");
  writeFileSync(file, page.html);
  return { url: pathToFileURL(file).href, cleanup: () => rmSync(dir, { recursive: true, force: true }) };
}
