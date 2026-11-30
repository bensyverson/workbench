// Records a finished built leg: node record.js <leg dir> <studio | press | gauge> <model>
// Copies the hand-in to ../runs/<date>-built-<task>-<model>/ with check.txt (the check run once more, not logged),
// log.jsonl (each run of the check with the files as they were then), observed.json (what observe.js counts: first
// run and last), metrics.json (scripts/lens-trial's transcript metrics: reads, commands, every path outside the leg's
// folder), brief.txt, REPLY.md and the transcript.

import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { readTranscript, metricsOf } from "../../lens-trial/metrics.js";
import { observe } from "./observe.js";
import { TASKS } from "./tasks.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const [from, name, model] = process.argv.slice(2);
if (!model || !Object.hasOwn(TASKS, name ?? "")) { console.error("usage: node record.js <leg dir> <studio | press | gauge> <model>"); process.exit(2); }
const task = /** @type {keyof typeof TASKS} */ (name);
const dir = resolve(from);

const date = new Date().toLocaleDateString("sv-SE");   // YYYY-MM-DD, local, as the other records are dated
let to = resolve(HERE, "../runs", `${date}-built-${task}-${model}`);
for (let n = 2; existsSync(to); n++) to = resolve(HERE, "../runs", `${date}-built-${task}-${model}-${n}`);
mkdirSync(to, { recursive: true });

/** Every file under a folder, by path. @param {string} at @returns {string[]} */
const walk = (at) => readdirSync(at, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(at, e.name)).map((f) => join(e.name, f)) : [e.name])).sort();
/** Whether a folder holds the same files as another. @param {string} a @param {string} b */
const same = (a, b) => existsSync(a) && existsSync(b) && walk(a).join() === walk(b).join() && walk(a).every((f) => readFileSync(join(a, f), "utf8") === readFileSync(join(b, f), "utf8"));

// what the leg was handed is not copied; a given package it changed is
const handed = new Set(["docs", "task.md", "rules.md", "check.sh", "hash.sh", "transcript.jsonl", "stderr.txt"]);
const given = join(`${dir}.kit`, "scripts/workbench-language-dogfood/built/given");
for (const p of TASKS[task].given) if (same(join(dir, p), join(given, p))) handed.add(p);
cpSync(dir, to, { recursive: true, filter: (src) => !(handed.has(basename(src)) && resolve(src, "..") === dir) });

const check = spawnSync(join(dir, "check.sh"), { encoding: "utf8", env: { ...process.env } });
writeFileSync(join(to, "check.txt"), `${check.stdout ?? ""}${check.stderr ?? ""}`);
// that run is the recorder's: the copied log.jsonl keeps the leg's own
const log = existsSync(join(to, "log.jsonl")) ? readFileSync(join(to, "log.jsonl"), "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l)) : [];
const files = Object.fromEntries(walk(to).filter((f) => f.endsWith(".js") || f.endsWith(".json")).map((f) => [f, readFileSync(join(to, f), "utf8")]));
const first = log.length ? { failed: log[0].failed, codes: log[0].codes, own: log[0].own, observed: observe(task, log[0].files) } : null;
writeFileSync(join(to, "observed.json"), `${JSON.stringify({ checks: log.length, codes: log.map((e) => [...e.codes, ...e.own]), first, last: observe(task, files) }, null, 2)}\n`);

if (existsSync(join(dir, "transcript.jsonl"))) {
  const m = metricsOf(readTranscript(dir), `${dir}/`);
  writeFileSync(join(to, "REPLY.md"), `${m.reply ?? "(no closing reply)"}\n`);
  writeFileSync(join(to, "metrics.json"), `${JSON.stringify({ task, model, ...m, reply: undefined }, null, 2)}\n`);
  writeFileSync(join(to, "transcript.jsonl.gz"), gzipSync(readFileSync(join(dir, "transcript.jsonl"))));
}
writeFileSync(join(to, "brief.txt"), readFileSync(join(HERE, "brief.md"), "utf8").split(/^---$/m)[1].trim().replaceAll("<DIR>", dir) + "\n");
console.log(to);
