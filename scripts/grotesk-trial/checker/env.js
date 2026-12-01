// The page in Node, for the Grotesk trial's checker: kit/core's Core on a leg's workbench file and package folder, the
// host's own session (frames ticked by hand) and its view modules. It decides nothing: loading, running, Controls,
// Grips, write-back and the render check are the kit's own code.

import { readFile } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { createCore } from "../../../kit/core/core.js";
import { createSession } from "../../../kit/page/host/session.js";
import { headless, loadRenders } from "../../../kit/page/host/view-check.js";
import { packagesOf } from "../../../kit/wb/index.js";
import { elementModulePath } from "../../../kit/package/index.js";
import { ENV } from "../../wb/env.js";
import { readListed, servedRoot } from "../../wb/package-files.js";

export { ENV };

/**
 * Opens a leg's workbench file as the page would, with its frames in the caller's hands.
 * @param {string} workbench  the file whose folder holds the package folders
 * @param {string} [text]  the text to open in place of the file's
 */
export async function openLeg(workbench, text) {
  const dir = dirname(resolve(workbench));
  const glue = { path: basename(workbench), text: text ?? (await readFile(workbench, "utf8")) };
  const root = servedRoot(dir);
  const names = packagesOf(glue.text);
  const read = await Promise.all(names.map((name) => readListed(join(dir, name), root)));
  const unread = read.flatMap((p) => p.diagnostics);
  const clock = headless();
  const core = createCore({ env: ENV, requestFrame: clock.requestFrame, createSession });
  core.add({ packages: Object.fromEntries(names.map((name, i) => [name, read[i].files])), glue });
  await core.open();
  core.report(unread);
  const run = core.run;
  if (run) { run.page.unlock?.(); }
  return { core, clock, names, dir };
}

/** Lets the Core's pending writes finish: a release is written back through promises. */
export const settle = async () => { for (let i = 0; i < 20; i++) await new Promise((r) => setImmediate(r)); };

/**
 * The render function of each render view, keyed `<part>.view.<view>`.
 * @param {any} loaded @returns {Promise<Record<string, (snapshot: any) => unknown>>}
 */
export async function rendersOf(loaded) {
  return (await loadRenders(loaded, ENV.importUrl)).renders;
}

/**
 * Each part's declared actions, with the function the host would import: `{ part, name, decl, fn }`.
 * @param {any} loaded
 */
export async function actionsOf(loaded) {
  const found = [];
  for (const part of /** @type {any[]} */ (loaded.composed?.parts ?? [])) {
    const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === part.dialect);
    for (const [name, decl] of Object.entries(/** @type {Record<string, any>} */ (pkg?.loaded?.ui?.actions ?? {}))) {
      const { path } = elementModulePath(pkg.files, decl.module);
      const url = path === null ? null : pkg.urls?.get(path) ?? null;
      let fn = null;
      let error = null;
      if (!url) error = `${decl.module} is not a module the package holds`;
      else {
        try { fn = (await ENV.importUrl(url))?.[decl.export] ?? null; if (typeof fn !== "function") { error = `${decl.module} exports no function named ${decl.export}`; fn = null; } } catch (e) { error = `${decl.module} did not load: ${e instanceof Error ? e.message : e}`; }
      }
      found.push({ part: /** @type {string} */ (part.name), name, decl, fn, error });
    }
  }
  return found;
}
