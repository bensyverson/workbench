// Records a finished leg: node record.js <leg dir> <task> <model>
// Copies the hand-in to runs/<date>-<task>-<model>/ with check.txt (the check run once more, not logged), log.jsonl
// (each run of the check with the files as they were then), observed.json (what the check counted for the reader:
// first run and last), metrics.json (scripts/lens-trial's transcript metrics: reads, commands, every path outside the
// leg's folder), brief.txt, REPLY.md and the transcript.

import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { readTranscript, metricsOf } from "../lens-trial/metrics.js";
import { checkHandIn } from "./check.js";
import * as define from "../../kit/define/index.js";
import { TASKS } from "./tasks.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const [from, task, model] = process.argv.slice(2);
if (!model || !Object.hasOwn(TASKS, task ?? "")) { console.error("usage: node record.js <leg dir> <task> <model>"); process.exit(2); }
const dir = resolve(from);

const date = new Date().toLocaleDateString("sv-SE");   // YYYY-MM-DD, local, as the other records are dated
let to = join(HERE, "runs", `${date}-${task}-${model}`);
for (let n = 2; existsSync(to); n++) to = join(HERE, "runs", `${date}-${task}-${model}-${n}`);
mkdirSync(to, { recursive: true });

const left = new Set(["docs", "refs", "draft-api.md", "rules.md", "task.md", "check.sh", "transcript.jsonl", "stderr.txt"]);
cpSync(dir, to, { recursive: true, filter: (src) => !(left.has(basename(src)) && resolve(src, "..") === dir) });

const files = Object.fromEntries(readdirSync(dir, { withFileTypes: true })
  .filter((e) => e.isFile() && (e.name.endsWith(".js") || e.name === "REPORT.md"))
  .map((e) => [e.name, readFileSync(join(dir, e.name), "utf8")]));
const last = checkHandIn(/** @type {keyof typeof TASKS} */ (task), files, { defineNames: Object.keys(define) });
const check = spawnSync(join(dir, "check.sh"), { encoding: "utf8", env: { ...process.env } });
writeFileSync(join(to, "check.txt"), `${check.stdout ?? ""}${check.stderr ?? ""}`);
// that run is the recorder's: log.jsonl keeps the leg's own
const log = existsSync(join(to, "log.jsonl")) ? readFileSync(join(to, "log.jsonl"), "utf8").trim().split("\n").filter(Boolean) : [];
const first = log.length ? JSON.parse(log[0]) : null;
writeFileSync(join(to, "observed.json"), `${JSON.stringify({ checks: log.length, first: first && { violations: first.violations, observed: first.observed }, last }, null, 2)}\n`);

if (existsSync(join(dir, "transcript.jsonl"))) {
  const m = metricsOf(readTranscript(dir), `${dir}/`);
  writeFileSync(join(to, "REPLY.md"), `${m.reply ?? "(no closing reply)"}\n`);
  writeFileSync(join(to, "metrics.json"), `${JSON.stringify({ task, model, ...m, reply: undefined }, null, 2)}\n`);
  writeFileSync(join(to, "transcript.jsonl.gz"), gzipSync(readFileSync(join(dir, "transcript.jsonl"))));
}
writeFileSync(join(to, "brief.txt"), readFileSync(join(HERE, "brief.md"), "utf8").split(/^---$/m)[1].trim().replaceAll("<DIR>", dir) + "\n");
console.log(to);
