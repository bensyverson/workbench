// Runs a script in headless WebKit (`sleepy`) and hands back what it returns. The page is written to a temp
// folder and read back with `sleepy dom`. Spike code.

import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/**
 * @param {string} body  the body of a function that gets `input` and returns JSON-able data
 * @param {unknown} input
 * @returns {any}
 */
export function inBrowser(body, input) {
  const dir = mkdtempSync(join(tmpdir(), "preview-spike-"));
  try {
    const file = join(dir, "page.html");
    const data = JSON.stringify(input).replaceAll("<", "\\u003c");
    writeFileSync(file, `<!doctype html><meta charset="utf-8"><body><script>
const result = (function (input) {${body}})(${data});
const out = document.createElement("script");
out.type = "application/json"; out.id = "out";
const bytes = new TextEncoder().encode(JSON.stringify(result));
let binary = "";
for (let i = 0; i < bytes.length; i += 32768) binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
out.textContent = btoa(binary);
document.body.replaceChildren(out);
</script>`);
    const run = spawnSync("sleepy", ["dom", pathToFileURL(file).href, "--wait-for", "#out", "--budget", "120000"], { encoding: "utf8", maxBuffer: 1 << 28 });
    if (run.status !== 0) throw new Error(`sleepy dom failed (exit ${run.status}): ${(run.stderr || run.stdout).slice(0, 500)}`);
    const found = /<script type="application\/json" id="out">([^<]*)<\/script>/.exec(run.stdout);
    if (!found) throw new Error("the page wrote no result");
    return JSON.parse(Buffer.from(found[1], "base64").toString("utf8"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * Screenshots a page of the given markup.
 * @param {string} html
 * @param {{ width: number, height: number, scale?: number, out: string }} options
 */
export function shot(html, { width, height, scale = 1, out }) {
  const dir = mkdtempSync(join(tmpdir(), "preview-spike-"));
  try {
    const file = join(dir, "page.html");
    writeFileSync(file, html);
    const run = spawnSync("sleepy", ["shot", pathToFileURL(file).href, "--size", `${width}x${height}`, "--scale", String(scale), "--out", out], { encoding: "utf8" });
    if (run.status !== 0) throw new Error(`sleepy shot failed (exit ${run.status}): ${(run.stderr || run.stdout).slice(0, 500)}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
