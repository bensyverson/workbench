// The Core a page would hold for a workbench file on disk, with the package folders beside it. Nothing ticks its
// frames: the person's run stays at its start.

import { readFile } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { createCore } from "../../kit/core/core.js";
import { createSession } from "../../kit/page/host/session.js";
import { headless } from "../../kit/page/host/view-check.js";
import { packagesOf } from "../../kit/wb/index.js";
import { ENV } from "../wb/env.js";
import { readListed, servedRoot } from "../wb/package-files.js";

export { ENV };

/**
 * @param {string} workbench  the file whose folder holds the packages
 * @param {string} [text]  the text to open, in place of the file's own
 */
export async function openCore(workbench, text) {
  const dir = dirname(resolve(workbench));
  const glue = { path: basename(workbench), text: text ?? (await readFile(workbench, "utf8")) };
  const root = servedRoot(dir);
  const names = packagesOf(glue.text);
  const read = await Promise.all(names.map((name) => readListed(join(dir, name), root)));
  const unread = read.flatMap((p) => p.diagnostics);
  const core = createCore({ env: ENV, requestFrame: headless().requestFrame, createSession });
  core.add({ packages: Object.fromEntries(names.map((name, i) => [name, read[i].files])), glue });
  await core.open();
  core.report(unread);
  return core;
}
