// @ts-nocheck
// Groups a .cpuprofile's self time into what a Rust/wasm core could take and what stays, plus the inclusive share
// of the render check and of kit/define's stack reading. usage: node 7soE7c-groups.mjs <file.cpuprofile>...
import { readFileSync } from "node:fs";
const GROUPS = [
  ["core: scheduler, hashing, IR/LIR/interp/emit", /\/kit\/(run|build|interp|lir|ir|emit|seam|harness)\//],
  ["package code (runtimes, kernels, render fns)", /^data:|7soE7c-mods|\/examples\//],
  ["builder: kit/define (runs author JS)", /\/kit\/define\//],
  ["load: parse, acorn, lower, workbench, package, core", /\/kit\/(parse|vendor|lower|workbench|package|core|bench|query)\//],
  ["views and page: kit/view, panel, page, wb", /\/kit\/(view|panel|page|wb|debugger|agent)\/|\/scripts\/wb\//],
];
for (const file of process.argv.slice(2)) {
  const p = JSON.parse(readFileSync(file, "utf8"));
  const byId = new Map(p.nodes.map((n) => [n.id, n]));
  const parent = new Map();
  for (const n of p.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
  const self = new Map();
  for (let i = 0; i < p.samples.length; i++) self.set(p.samples[i], (self.get(p.samples[i]) ?? 0) + (p.timeDeltas[i + 1] ?? 0) / 1000);
  const g = new Map(); let total = 0, check = 0, stack = 0, rebuild = 0;
  for (const [id, ms] of self) {
    total += ms;
    const n = byId.get(id); const url = n.callFrame.url; const fn = n.callFrame.functionName;
    let k = fn === "(garbage collector)" ? "engine: GC" : fn === "(idle)" ? "idle" : !url ? "engine: VM, compile, native" : url.startsWith("node:") ? "engine: node internals (module compile, stack format)" : null;
    if (!k) k = (GROUPS.find(([, re]) => re.test(url)) ?? ["other"])[0];
    g.set(k, (g.get(k) ?? 0) + ms);
    let inCheck = false, inStack = false, inRebuild = false;
    for (let x = id; x !== undefined; x = parent.get(x)) {
      const c = byId.get(x).callFrame;
      if (c.functionName === "renderDiagnostics" || c.functionName === "checkPanelView") inCheck = true;
      if (c.functionName === "outsideFrames" || c.functionName === "errorSite") inStack = true;
      if (c.functionName === "partAgain") inRebuild = true;
    }
    if (inCheck) check += ms; if (inStack) stack += ms; if (inRebuild) rebuild += ms;
  }
  console.log(`\n${file.split("/").slice(-2).join("/")}: ${total.toFixed(0)} ms sampled`);
  for (const [k, v] of [...g].sort((a, b) => b[1] - a[1])) console.log(`  ${(100 * v / total).toFixed(1).padStart(5)}%  ${v.toFixed(0).padStart(6)} ms  ${k}`);
  console.log(`  inclusive: render check ${(100 * check / total).toFixed(1)}%, part rebuilds ${(100 * rebuild / total).toFixed(1)}%, kit/define stack reading ${(100 * stack / total).toFixed(1)}%`);
}
