// @ts-nocheck
// Aggregates a .cpuprofile's self time by kit module, by file and by function.
// usage: node 7soE7c-agg.mjs <file.cpuprofile> [topN] [--from <ms>] [--to <ms>]
import { readFileSync } from "node:fs";
const args = process.argv.slice(2);
const file = args[0];
const top = Number(args[1] && !args[1].startsWith("--") ? args[1] : 25);
const fromI = args.indexOf("--from"), toI = args.indexOf("--to");
const from = fromI >= 0 ? Number(args[fromI + 1]) : -Infinity;
const to = toI >= 0 ? Number(args[toI + 1]) : Infinity;
const p = JSON.parse(readFileSync(file, "utf8"));
const byId = new Map(p.nodes.map((n) => [n.id, n]));
const self = new Map();
let t = p.startTime;
for (let i = 0; i < p.samples.length; i++) {
  t += p.timeDeltas[i];
  const ms = (t - p.startTime) / 1000;
  if (ms < from || ms > to) continue;
  const dt = (p.timeDeltas[i + 1] ?? 0) / 1000;
  const id = p.samples[i];
  self.set(id, (self.get(id) ?? 0) + dt);
}
const repo = "/Users/ben/git/workbench/";
function where(url) {
  if (!url) return "(native/vm)";
  if (url.startsWith("node:")) return "node:internal";
  if (url.startsWith("data:")) return "data: (package/glue module)";
  let u = url.replace("file://", "");
  if (u.startsWith(repo)) u = u.slice(repo.length);
  return u;
}
function category(url, fn) {
  if (fn === "(garbage collector)") return "GC";
  if (fn === "(idle)") return "(idle)";
  if (fn === "(program)") return "(program: VM, compile, parse JS)";
  const w = where(url);
  const m = w.match(/^kit\/([^/]+)\//);
  if (m) return "kit/" + m[1];
  if (w.startsWith("scripts/")) return w.split("/").slice(0, 2).join("/");
  if (w.startsWith("examples/")) return "examples (package code)";
  return w;
}
const cat = new Map(), files = new Map(), fns = new Map();
let total = 0;
for (const [id, ms] of self) {
  const n = byId.get(id);
  const { url, functionName, lineNumber } = n.callFrame;
  const fn = functionName || "(anonymous)";
  total += ms;
  const c = category(url, fn);
  cat.set(c, (cat.get(c) ?? 0) + ms);
  const f = where(url);
  files.set(f, (files.get(f) ?? 0) + ms);
  const k = `${fn}  ${f}:${lineNumber + 1}`;
  fns.set(k, (fns.get(k) ?? 0) + ms);
}
const show = (title, m, n) => {
  console.log(`\n## ${title}`);
  for (const [k, v] of [...m].sort((a, b) => b[1] - a[1]).slice(0, n))
    console.log(`${v.toFixed(1).padStart(9)} ms ${((100 * v) / total).toFixed(1).padStart(5)}%  ${k}`);
};
// inclusive time: each sample counted once per distinct function on its stack
const parent = new Map();
for (const n of p.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
const incl = new Map();
for (const [id, ms] of self) {
  const seen = new Set();
  for (let x = id; x !== undefined; x = parent.get(x)) {
    const n = byId.get(x); const f = where(n.callFrame.url);
    const k = `${n.callFrame.functionName || "(anonymous)"}  ${f}:${n.callFrame.lineNumber + 1}`;
    if (!seen.has(k)) { seen.add(k); incl.set(k, (incl.get(k) ?? 0) + ms); }
  }
}
console.log(`total sampled ${total.toFixed(1)} ms (window ${from}..${to})`);
show("by category", cat, 30);
show("by file", files, top);
show("by function", fns, top);
if (process.argv.includes("--incl")) show("inclusive (kit and package only)", new Map([...incl].filter(([k]) => /kit\/|data:/.test(k))), top * 2);
