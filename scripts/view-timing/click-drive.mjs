// The data desk's clock is `.demand`: a bundled page posts nothing until a person clicks. This
// opens a bundled page in sleepy (as scripts/page-cadence/drive.mjs does, with its instrument
// at the head), clicks one element matching a selector, waits, and prints the worker's per-op
// times -- the page's answer to one click is the view function plus the run's wiring and diff.
//
//   node scripts/view-timing/click-drive.mjs <page.html> <css selector> [--seconds 4] [--clicks 3]
// @ts-nocheck
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const page = process.argv[2];
const selector = process.argv[3];
if (!page || !selector || page.startsWith("--")) {
  console.error("usage: node scripts/view-timing/click-drive.mjs <page.html> <css selector> [--seconds 4] [--clicks 3]");
  process.exit(2);
}
const arg = (name, dflt) => {
  const i = process.argv.indexOf(name);
  return i < 0 ? dflt : process.argv[i + 1];
};
const SECONDS = Number(arg("--seconds", "4"));
const CLICKS = Number(arg("--clicks", "3"));

const inst = readFileSync(new URL("../page-cadence/instrument.html", import.meta.url), "utf8");
const out = page.replace(/\.html$/, "") + ".click.html";
writeFileSync(out, readFileSync(page, "utf8").replace("<head>", "<head>\n" + inst));
const name = `view-timing-click-${process.pid}`;
const opened = spawnSync("sleepy", ["open", `file://${out}`, "--name", name, "--idle-timeout", "300"], { encoding: "utf8" });
if (opened.status !== 0) throw new Error(opened.stderr || opened.stdout);
const inPage = (script) => {
  const run = spawnSync("sleepy", ["eval", "--session", name, "--budget", String(SECONDS * 1000 + 60000), "--file", "-"], { input: script, encoding: "utf8", maxBuffer: 1 << 26 });
  if (run.status !== 0) throw new Error(`sleepy failed: ${(run.stderr || run.stdout).slice(0, 800)}`);
  const o = JSON.parse(run.stdout);
  return typeof o === "string" && o.startsWith("{") ? JSON.parse(o) : o;
};
try {
  const script = `
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const L = window.__wbLog;
for (let i = 0; i < 200 && !document.querySelector(${JSON.stringify(selector)}); i++) await sleep(100);
const target = document.querySelector(${JSON.stringify(selector)});
if (!target) return { error: "no element matches " + ${JSON.stringify(selector)} };
await sleep(1000);
const start = performance.now();
for (let c = 0; c < ${CLICKS}; c++) {
  for (const type of ["pointerdown", "pointerup"]) {
    target.dispatchEvent(new PointerEvent(type, { bubbles: true }));
  }
  target.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  await sleep(400);
}
await sleep(${SECONDS * 1000});
const wall = performance.now() - start;
const posts = L.posts.filter((p) => p.t >= start);
const ans = new Map(L.answers.filter((a) => a.id).map((a) => [a.id, a]));
const by = {};
for (const p of posts) {
  const o = by[p.op] || (by[p.op] = { n: 0, works: [], lats: [] });
  o.n++;
  const a = ans.get(p.id);
  if (a) { o.works.push(a.w); o.lats.push(a.t - p.t); }
}
const med = (xs) => xs.length ? xs.slice().sort((x, y) => x - y)[Math.floor(xs.length / 2)] : null;
const out = {};
for (const [op, o] of Object.entries(by)) {
  out[op] = { n: o.n, workMed: med(o.works), workMax: o.works.length ? Math.max(...o.works) : null, latMed: med(o.lats), workerShare: ((o.works.reduce((a, b) => a + b, 0)) / wall * 100).toFixed(1) + "%" };
}
return { wall: Math.round(wall), ops: out, updatingMarks: document.querySelectorAll("[data-wb-updating]").length };
`;
  const r = inPage(script);
  console.log(JSON.stringify(r, null, 1));
} finally {
  spawnSync("sleepy", ["close", "--session", name], { encoding: "utf8" });
}