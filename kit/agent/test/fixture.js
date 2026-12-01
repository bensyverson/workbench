// A Core as a page holds it, on an example workbench: examples/survey and examples/views, neither a founding one.

import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createCore } from "../../core/core.js";
import { importedPackages } from "../../core/sources.js";
import { createSession } from "../../page/host/session.js";
import { headless } from "../../page/host/view-check.js";
import { ENV } from "../../../scripts/wb/env.js";
import { readListed, servedRoot } from "../../../scripts/wb/package-files.js";
import { createEvalTool } from "../tool.js";

export { ENV };

const examples = fileURLToPath(new URL("../../../examples/", import.meta.url));

/** @param {"survey" | "views"} name */
export async function sources(name) {
  const dir = join(examples, name);
  const text = await readFile(join(dir, "workbench.js"), "utf8");
  const names = importedPackages(text).filter((n) => !n.startsWith("kit/"));
  const read = await Promise.all(names.map((n) => readListed(join(dir, n), servedRoot(dir))));
  return { glue: { path: "workbench.js", text }, packages: Object.fromEntries(names.map((n, i) => [n, read[i].files])) };
}

/** A Core with the example open, its frames ticked by hand. @param {"survey" | "views"} [name] @param {(text: string) => string} [change] */
export async function opened(name = "survey", change = (text) => text) {
  const given = await sources(name);
  const glue = { ...given.glue, text: change(given.glue.text) };
  const h = headless();
  const core = createCore({ env: ENV, requestFrame: h.requestFrame, createSession });
  core.add({ packages: given.packages, glue });
  await core.open();
  return { core, h, text: glue.text, packages: given.packages };
}

/**
 * A Core and its eval tool, with every step the tool reported and a way to run code in it.
 * @param {Awaited<ReturnType<typeof opened>>} bench
 * @param {Partial<Parameters<typeof createEvalTool>[0]>} [options]
 */
export function toolOn(bench, options = {}) {
  /** @type {import("../tool.js").Step[]} */
  const steps = [];
  const made = createEvalTool({ core: bench.core, env: ENV, onStep: (s) => steps.push(s), ...options });
  /** @param {string} code @param {{ signal?: AbortSignal }} [context] */
  const run = (code, context) => made.tool.execute({ code }, context);
  return { ...made, steps, run };
}
