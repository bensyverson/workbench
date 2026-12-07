// Interleaved rounds of FM's `voice` (0.01 s to <large> s at 44.1 kHz) under several settings, on the
// experiment runner (target/interp-speed-exp, built with fm-experiment.patch or rc-experiment.patch
// applied). Each setting is a process of its own (time-exp.mjs, steady state, 7 samples); the order
// rotates each round; each round prints `uptime`'s load before and after, every setting's ns a sample
// and its ratio to the first setting listed for the same file; then the medians and each result
// (a setting whose result changes between rounds is flagged). See README.md.
//
//   node scripts/lir-counts/fm-rounds.mjs <rounds> <large seconds> <label>=<file>:<EXP>:<STRIP>[:<node flag>,...] ...

import { execFileSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const runner = root + "/target/interp-speed-exp/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm";
const [rounds, secs, ...specs] = process.argv.slice(2);
if (!secs || specs.length === 0) {
  console.error("usage: fm-rounds.mjs <rounds> <large seconds> <label>=<file>:<EXP>:<STRIP>[:<node flag>,...] ...");
  process.exit(2);
}
const units = Math.floor(Number(secs) * 44100);
const settings = specs.map((s) => {
  const [label, rest] = s.split("=");
  const [file, exp, strip, flags] = rest.split(":");
  return { label, file, exp, strip, flags: flags ? flags.split(",") : [] };
});
const load = () => execFileSync("uptime").toString().trim().replace(/.*load averages?: /, "");
const times = new Map(settings.map((s) => [s.label, []]));
const results = new Map();
for (let r = 0; r < Number(rounds); r++) {
  const before = load();
  const got = new Map();
  for (let i = 0; i < settings.length; i++) {
    const s = settings[(i + r) % settings.length];
    const env = { ...process.env, RUNNER: runner, EXP: s.exp || "0" };
    if (s.strip) env.STRIP = s.strip;
    else delete env.STRIP;
    const args = [...s.flags, here + "/time-exp.mjs", s.file, "voice", "[220.0, 0.01, 44100.0]", `[220.0, ${secs}, 44100.0]`, "441", String(units), "--samples", "7"];
    const out = execFileSync("node", args, { env }).toString();
    const m = out.match(/: ([\d.]+) (ns|us) a unit .*-> (.*)$/m);
    if (!m) throw new Error(`${s.label}: no timing in ${out}`);
    const ns = Number(m[1]) * (m[2] === "us" ? 1000 : 1);
    got.set(s.label, ns);
    times.get(s.label).push(ns);
    if (!results.has(s.label)) results.set(s.label, m[3]);
    else if (results.get(s.label) !== m[3]) console.log(`RESULT CHANGED ${s.label}: ${m[3]}`);
  }
  const base = new Map();
  for (const s of settings) if (!base.has(s.file)) base.set(s.file, s.label);
  const row = settings.map((s) => `${s.label} ${got.get(s.label).toFixed(1)} (${(got.get(s.label) / got.get(base.get(s.file))).toFixed(3)})`);
  console.log(`round ${r + 1} (load ${before} -> ${load()}): ${row.join(", ")}`);
}
const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};
console.log("medians: " + settings.map((s) => `${s.label} ${median(times.get(s.label)).toFixed(1)}`).join(", "));
console.log("minimums: " + settings.map((s) => `${s.label} ${Math.min(...times.get(s.label)).toFixed(1)}`).join(", "));
for (const s of settings) console.log(`result ${s.label}: ${results.get(s.label)}`);
