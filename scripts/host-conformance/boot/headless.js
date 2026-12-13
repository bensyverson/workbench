// The headless side: the page `wb bundle` writes for a fixture, and what `wb run` prints for each of the fixture's panes.

import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { ROOT } from "../page.js";
import { tokensOfRows } from "./tokens.js";

const run = promisify(execFile);

/** @typedef {import("./fixtures.js").Fixture} Fixture */

/** @param {Fixture} f @returns {string[]} the `--package` flags */
function packageFlags(f) {
  return f.packages.flatMap((p) => ["--package", join(ROOT, p)]);
}

/**
 * The single-file page `wb bundle` writes for the fixture (the core is the one `wb` holds).
 * @param {string} wb
 * @param {Fixture} f
 * @returns {Promise<string>} the page's HTML
 */
export async function bundlePage(wb, f) {
  const dir = mkdtempSync(join(tmpdir(), "boot-bundle-"));
  try {
    const out = join(dir, "page.html");
    await run(wb, ["bundle", join(ROOT, f.bench), ...packageFlags(f), "--out", out], { cwd: ROOT, maxBuffer: 1 << 28 });
    return readFileSync(out, "utf8");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * What `wb run` prints for each pane, as the tokens the page's DOM is compared against.
 * @param {string} wb
 * @param {Fixture} f
 * @returns {Promise<Map<string, { markup: boolean, tokens: import("./tokens.js").Token[] }>>}
 */
export async function headlessPanes(wb, f) {
  const args = ["run", join(ROOT, f.bench), ...packageFlags(f), "--json"];
  const script = f.panes.map((p) => `print pane=${p}\n`).join("");
  const child = run(wb, args, { cwd: ROOT, maxBuffer: 1 << 29 });
  child.child.stdin?.end(script);
  const { stdout } = await child;
  /** @type {Map<string, string[]>} */
  const rows = new Map(f.panes.map((p) => [p, []]));
  for (const line of stdout.split("\n")) {
    if (!line.startsWith("{")) continue;
    const answer = JSON.parse(line);
    for (const r of answer.rows ?? []) if (r.kind === "view" && rows.has(r.pane)) /** @type {string[]} */ (rows.get(r.pane)).push(r.line);
  }
  return new Map([...rows].map(([name, lines]) => [name, tokensOfRows(lines)]));
}
