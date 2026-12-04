// @ts-nocheck
// Times a gallery workbench headless, in-process (no worker): read, open (load + build), play (run + views).
// usage: node 7soE7c-drive.mjs <workbench.js> [--input <spec> ...] [--edits <n> <template with %T and %V>] [--reps <n>]
import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { performance } from "node:perf_hooks";
const repo = "/private/tmp/claude-501/s/406262902075/scratchpad/7soE7c-copy/";
const { open, play, packagesOf, format } = await import(repo + "kit/wb/index.js");
const { glueOf } = await import(repo + "kit/core/sources.js");
const { readListed, servedRoot } = await import(repo + "scripts/wb/package-files.js");
const { ENV } = await import(repo + "scripts/wb/env.js");

const argv = process.argv.slice(2);
const target = argv[0];
const inputs = [];
let reps = 1; let profDir = null; let rebuilds = 0;
for (let i = 1; i < argv.length; i++) {
  if (argv[i] === "--input") inputs.push(argv[++i]);
  else if (argv[i] === "--reps") reps = Number(argv[++i]);
  else if (argv[i] === "--prof") profDir = argv[++i];
  else if (argv[i] === "--rebuilds") rebuilds = Number(argv[++i]);
  else if (argv[i] === "--edits") {
    const n = Number(argv[++i]); const tpl = argv[++i]; const vals = argv[++i].split(",");
    for (let k = 1; k <= n; k++) inputs.push(tpl.replace("%T", String(k)).replace("%V", vals[k % vals.length]));
  }
}
const statOf = (p) => { try { return statSync(p); } catch { return null; } };
async function readGlue() {
  const { glue } = glueOf(target, new Uint8Array(readFileSync(target)));
  const found = packagesOf(glue.text).map((name) => [name, join(dirname(target), name)]).filter(([, d]) => statOf(d)?.isDirectory());
  const root = servedRoot(dirname(target));
  const fetched = await Promise.all(found.map(async ([name, dir]) => [name, await readListed(dir, root)]));
  return { glue, packages: Object.fromEntries(fetched.map(([n, p]) => [n, p.files])), roots: Object.fromEntries(found), problems: fetched.flatMap(([, p]) => p.diagnostics) };
}
import { Session } from "node:inspector/promises";
import { writeFileSync, mkdirSync } from "node:fs";
const insp = new Session(); insp.connect();
await insp.post("Profiler.enable"); await insp.post("Profiler.setSamplingInterval", { interval: 200 });
async function phase(name, f) {
  if (!profDir) return f();
  await insp.post("Profiler.start");
  const out = await f();
  const { profile } = await insp.post("Profiler.stop");
  mkdirSync(profDir, { recursive: true }); writeFileSync(join(profDir, name + ".cpuprofile"), JSON.stringify(profile));
  return out;
}
const t0 = performance.now();
const source = await readGlue();
const t1 = performance.now();
for (let r = 0; r < reps; r++) {
  const a = performance.now();
  const opened = await phase("open" + r, () => open(source, ENV));
  const b = performance.now();
  if (rebuilds) {
    const part = opened.loaded.composed.parts.find((p) => !String(p.name).startsWith("page"))?.name;
    opened.loaded.rebuild(part, {}, {});
    const s0 = performance.now();
    await phase("rebuild" + r, async () => { for (let k = 0; k < rebuilds; k++) opened.loaded.rebuild(part, {}, {}); });
    console.log(`rebuild of ${part}: ${((performance.now() - s0) / rebuilds).toFixed(1)} ms each over ${rebuilds}`);
  }
  let nReb = 0, msReb = 0; const orig = opened.loaded.rebuild; opened.loaded.rebuild = (...a) => { nReb++; const t = performance.now(); try { return orig(...a); } finally { msReb += performance.now() - t; } };
  const base = await phase("play" + r, () => play(opened, { seed: 0 }, ENV));
  const c = performance.now();
  let line = `rep ${r}: open ${(b - a).toFixed(1)} ms, play(no input) ${(c - b).toFixed(1)} ms`;
  if (inputs.length) {
    const rep = await phase("edits" + r, () => play(opened, { seed: 0, inputs }, ENV));
    const d = performance.now();
    line += `, play(${inputs.length} inputs) ${(d - c).toFixed(1)} ms => ${((d - c - (c - b)) / inputs.length).toFixed(2)} ms/input marginal`;
    if (r === reps - 1) console.log(format(rep).split("\n").slice(-4).join("\n"));
  } else if (r === reps - 1) console.log(format(base).split("\n").slice(-3).join("\n"));
  console.log(line + `; rebuild calls during play(s): ${nReb}, ${msReb.toFixed(0)} ms`);
}
console.log(`read files ${(t1 - t0).toFixed(1)} ms (first module imports of the kit happened before t0)`);
