#!/usr/bin/env node
// Counts low-contrast text on the workbench page for every example workbench, in a theme, with `sleepy contrast`.
// Usage and what it counts: README.md.

import { execFile } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs, promisify } from "node:util";

const exec = promisify(execFile);
const root = fileURLToPath(new URL("../../", import.meta.url));

const { values } = parseArgs({
  options: {
    base: { type: "string", default: "http://127.0.0.1:8765" },
    theme: { type: "string", multiple: true, default: ["dark"] },
    min: { type: "string", default: "3" },
    only: { type: "string" },
    list: { type: "boolean", default: false },
    jobs: { type: "string", default: "3" },
  },
});

/** One composition per folder of views: the gallery's entries (a package's later presets add no view), then the folders with a workbench file that the gallery does not list. */
function compositions() {
  /** @type {{ name: string, query: string }[]} */
  const found = [];
  const seen = new Set();
  for (const e of JSON.parse(readFileSync(join(root, "examples/gallery/gallery.json"), "utf8"))) {
    if (seen.has(e.path)) continue;
    seen.add(e.path);
    found.push({ name: e.name, query: e.preset ? `?packages=/${e.path}/&preset=${e.preset}` : `?workbench=/${e.path}/workbench.js` });
  }
  for (const folder of readdirSync(join(root, "examples/gallery"), { withFileTypes: true })) {
    const path = `examples/gallery/${folder.name}`;
    if (folder.isDirectory() && !seen.has(path) && !seen.has(`${path}/fm`) && existsSync(join(root, path, "workbench.js"))) found.push({ name: folder.name, query: `?workbench=/${path}/workbench.js` });
  }
  return values.only ? found.filter((c) => values.only?.split(",").includes(c.name)) : found;
}

const READY = "js:!/starting|loading/.test(document.getElementById('status').textContent) && !document.querySelector('.view-slot > span.dim')";

/** @param {{ name: string, query: string }} c @param {string} theme */
async function measure(c, theme) {
  const args = ["contrast", `${values.base}/kit/page/host/index.html${c.query}`, "--theme", theme, "--min", values.min, "--size", "1600x1000", "--inject", join(root, "scripts/theme-contrast/unhide-panes.js"), "--wait-for", READY, "--budget", "90000"];
  let out;
  try { out = (await exec("sleepy", args, { maxBuffer: 1 << 26 })).stdout; } catch (e) {
    const failed = /** @type {{ code?: number, stdout?: string, stderr?: string }} */ (e);
    if (failed.code !== 1 || !failed.stdout) return { name: c.name, theme, error: (failed.stderr || String(e)).trim().split("\n").pop() };
    out = failed.stdout;
  }
  const report = JSON.parse(out);
  // sleepy's path starts at an element's id where it has one, so the host's chrome is what is named and a view the rest
  const inChrome = (/** @type {{ path: string }} */ f) => /dock-strip|dock-flat|view-tabbar|^(header|div#app|section#view-)/.test(f.path);
  const views = report.failures.filter((/** @type {{ path: string }} */ f) => !inChrome(f));
  return { name: c.name, theme, checked: report.checked, views: views.length, host: report.failures.length - views.length, unmeasured: report.unmeasured.length, failures: report.failures };
}

const todo = values.theme.flatMap((theme) => compositions().map((c) => ({ c, theme })));
/** @type {Awaited<ReturnType<typeof measure>>[]} */
const results = new Array(todo.length);
let next = 0;
await Promise.all(Array.from({ length: Number(values.jobs) }, async () => {
  while (next < todo.length) { const i = next++; results[i] = await measure(todo[i].c, todo[i].theme); }
}));

console.log("theme  composition                checked  in views  host chrome  unmeasured");
for (const r of results) {
  if ("error" in r) { console.log(`${r.theme.padEnd(6)} ${r.name.padEnd(26)} error: ${r.error}`); continue; }
  console.log(`${r.theme.padEnd(6)} ${r.name.padEnd(26)} ${String(r.checked).padStart(7)} ${String(r.views).padStart(9)} ${String(r.host).padStart(12)} ${String(r.unmeasured).padStart(11)}`);
  if (values.list) for (const f of /** @type {any[]} */ (r.failures)) console.log(`    ${f.ratio}:1 ${f.foreground} on ${f.background} ${JSON.stringify(f.text.slice(0, 40))} ${f.path.slice(-90)}`);
}
for (const theme of values.theme) {
  const mine = results.filter((r) => r.theme === theme && !("error" in r));
  console.log(`total ${theme}: ${mine.reduce((n, r) => n + /** @type {any} */ (r).views, 0)} in views, ${mine.reduce((n, r) => n + /** @type {any} */ (r).host, 0)} in host chrome, over ${mine.length} compositions`);
}
