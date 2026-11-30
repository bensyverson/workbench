// Records a finished leg: node record.js <leg dir> <task> <model>
// Copies the hand-in to runs/<date>-built-<task>-<model>/ with check.txt (the check run once more), log.jsonl,
// metrics.json (scripts/lens-trial's transcript metrics: reads, commands, every path outside the leg's folder),
// brief.txt, REPLY.md and the transcript.

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { readTranscript, metricsOf } from "../../lens-trial/metrics.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const [from, task, model] = process.argv.slice(2);
if (!model) { console.error("usage: node record.js <leg dir> <task> <model>"); process.exit(2); }
const dir = resolve(from);

const date = new Date().toLocaleDateString("sv-SE");   // YYYY-MM-DD, local, as the other records are dated
let to = resolve(HERE, "../runs", `${date}-built-${task}-${model}`);
for (let n = 2; existsSync(to); n++) to = resolve(HERE, "../runs", `${date}-built-${task}-${model}-${n}`);
mkdirSync(to, { recursive: true });

const left = new Set(["docs", "task.md", "rules.md", "check.sh", "hash.sh", "transcript.jsonl", "stderr.txt"]);
cpSync(dir, to, { recursive: true, filter: (src) => !(left.has(basename(src)) && resolve(src, "..") === dir) });

let check;
try { check = execFileSync(join(dir, "check.sh"), { encoding: "utf8", env: { ...process.env } }); } catch (e) {
  const err = /** @type {{ stdout?: string, stderr?: string }} */ (e);
  check = `${err.stdout ?? ""}${err.stderr ?? ""}`;
}
writeFileSync(join(to, "check.txt"), check);
if (existsSync(join(dir, "transcript.jsonl"))) {
  const m = metricsOf(readTranscript(dir), `${dir}/`);
  writeFileSync(join(to, "REPLY.md"), `${m.reply ?? "(no closing reply)"}\n`);
  writeFileSync(join(to, "metrics.json"), `${JSON.stringify({ task, model, ...m, reply: undefined }, null, 2)}\n`);
  writeFileSync(join(to, "transcript.jsonl.gz"), gzipSync(readFileSync(join(dir, "transcript.jsonl"))));
}
writeFileSync(join(to, "brief.txt"), readFileSync(join(HERE, "brief.md"), "utf8").split(/^---$/m)[1].trim().replaceAll("<DIR>", dir) + "\n");
console.log(to);
