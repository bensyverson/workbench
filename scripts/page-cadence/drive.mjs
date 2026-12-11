// @ts-nocheck
// The bundled page's cadence in headless WebKit (leaf loRuJ5): opens a page instrumented by instrument.html in sleepy,
// presses keys (six by default, held), and reports what the run worker's calls cost while it plays: per op, how many,
// the worker's own time per call (before the slowdown), the answer's latency, and the share of the worker each op held
// (its time times the slowdown, over the wall time). Also the `updating` marks and the status line's underruns.
// `node scripts/page-cadence/drive.mjs <page.html> [--seconds 6] [--slow 1] [--burn 0] [--keys zxcvbn]`; README.md.
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { summarize } from "./cadence-stats.js";

const page = process.argv[2];
if (!page || page.startsWith("--")) {
  console.error("usage: node scripts/page-cadence/drive.mjs <page.html> [--seconds 6] [--slow 1] [--burn 0] [--keys zxcvbn]");
  process.exit(2);
}
const arg = (name, dflt) => {
  const i = process.argv.indexOf(name);
  return i < 0 ? dflt : process.argv[i + 1];
};
const SECONDS = Number(arg("--seconds", "6"));
const SLOW = Number(arg("--slow", "1"));
const BURN = Number(arg("--burn", "0"));
const KEYS = [...arg("--keys", "zxcvbn")];

const inst = readFileSync(new URL("./instrument.html", import.meta.url), "utf8");
const out = page.replace(/\.html$/, "") + ".cadence.html";
writeFileSync(out, readFileSync(page, "utf8").replace("<head>", "<head>\n" + inst));
const name = `page-cadence-${process.pid}`;
const opened = spawnSync("sleepy", ["open", `file://${out}#slow=${SLOW}&burn=${BURN}`, "--name", name, "--idle-timeout", "300"], { encoding: "utf8" });
if (opened.status !== 0) throw new Error(opened.stderr || opened.stdout);
const inPage = (script) => {
  const run = spawnSync("sleepy", ["eval", "--session", name, "--budget", String(SECONDS * 1000 + 50000), "--file", "-"], { input: script, encoding: "utf8", maxBuffer: 1 << 26 });
  if (run.status !== 0) throw new Error(`sleepy failed: ${(run.stderr || run.stdout).slice(0, 800)}`);
  const o = JSON.parse(run.stdout);
  return typeof o === "string" && o.startsWith("{") ? JSON.parse(o) : o;
};
try {
  const script = `
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const L = window.__wbLog;
const summarize = ${summarize.toString()};
for (let i = 0; i < 200 && !document.querySelector("svg, canvas"); i++) await sleep(100);
await sleep(2000);
document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
const start = performance.now();
for (const k of ${JSON.stringify(KEYS)}) document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: k, code: "Key" + k.toUpperCase(), bubbles: true }));
await sleep(${SECONDS * 1000});
const wall = performance.now() - start;
const posts = L.posts.filter((p) => p.t >= start);
const ops = summarize(posts, L.answers, wall, ${SLOW});
const marks = L.marks.filter((m) => m.t >= start);
const status = [...document.querySelectorAll("*")].map((e) => e.childNodes.length === 1 && e.firstChild.nodeType === 3 ? e.textContent : "").filter((t) => t.length < 200 && /underrun/i.test(t)).slice(0, 4);
return JSON.stringify({ slow: ${SLOW}, burn: ${BURN}, seconds: Math.round(wall) / 1000, ops, updatingMarks: marks.filter((m) => m.n > 0).length, status });
`;
  console.log(JSON.stringify(inPage(script), null, 1));
} finally {
  spawnSync("sleepy", ["close", name]);
}
