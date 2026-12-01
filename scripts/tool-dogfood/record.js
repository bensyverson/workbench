// Records a finished tool leg: node record.js <leg dir> <model>
// Copies the hand-in to runs/<date>-bench-<model>/ with check.txt (the check run once more, not logged), log.jsonl
// (each run of the check with the files as they were then), observed.json (what observe.js counts: first run and
// last), metrics.json (scripts/lens-trial's transcript metrics), brief.txt, REPLY.md and the transcript.

import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";
import { readTranscript, metricsOf } from "../lens-trial/metrics.js";
import { walk } from "../workbench-language-dogfood/built/check.js";
import { observe } from "./observe.js";
import { GIVEN } from "./setup.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));

/** Whether a folder holds the same files as another. @param {string} a @param {string} b */
const same = (a, b) => existsSync(a) && existsSync(b) && walk(a).join() === walk(b).join() && walk(a).every((f) => readFileSync(join(a, f), "utf8") === readFileSync(join(b, f), "utf8"));

/** The brief every leg of the built packets gets, for this leg. @param {string} dir */
export const briefFor = (dir) => readFileSync(join(HERE, "../workbench-language-dogfood/built/brief.md"), "utf8").split(/^---$/m)[1].trim().replaceAll("<DIR>", dir);

/** @param {string} from  the leg's folder @param {string} model @param {string} [runs] @returns {string} the record's folder */
export function record(from, model, runs = join(HERE, "runs")) {
  const dir = resolve(from);
  const date = new Date().toLocaleDateString("sv-SE");   // YYYY-MM-DD, local, as the other records are dated
  let to = join(runs, `${date}-bench-${model}`);
  for (let n = 2; existsSync(to); n++) to = join(runs, `${date}-bench-${model}-${n}`);
  mkdirSync(to, { recursive: true });

  // what the leg was handed is not copied; a given package it changed is, and workbench.js always
  const handed = new Set(["docs", "task.md", "rules.md", "check.sh", "hash.sh", "transcript.jsonl", "stderr.txt"]);
  for (const p of GIVEN) if (same(join(dir, p), join(`${dir}.kit`, "scripts/tool-dogfood/given", p))) handed.add(p);
  cpSync(dir, to, { recursive: true, filter: (src) => !(handed.has(basename(src)) && resolve(src, "..") === dir) && basename(src) !== "log.jsonl" });
  // before the recorder's own run of the check, which would add to it
  const logged = join(dir, "log.jsonl");
  const text = existsSync(logged) ? readFileSync(logged, "utf8") : "";
  if (text) writeFileSync(join(to, "log.jsonl"), text);

  const check = spawnSync(join(dir, "check.sh"), { encoding: "utf8" });
  writeFileSync(join(to, "check.txt"), `${check.stdout ?? ""}${check.stderr ?? ""}`);
  if (text) writeFileSync(logged, text);

  const log = text.trim().split("\n").filter(Boolean).map((l) => JSON.parse(l));
  const files = Object.fromEntries(readdirSync(to, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && (e.name.endsWith(".js") || e.name.endsWith(".json")))
    .map((e) => { const path = join(e.parentPath, e.name); return [path.slice(to.length + 1), readFileSync(path, "utf8")]; }));
  const first = log.length ? { failed: log[0].failed, codes: log[0].codes, own: log[0].own, observed: observe(log[0].files) } : null;
  writeFileSync(join(to, "observed.json"), `${JSON.stringify({ checks: log.length, codes: log.map((e) => [...e.codes, ...e.own]), first, last: observe(files) }, null, 2)}\n`);

  if (existsSync(join(dir, "transcript.jsonl"))) {
    const m = metricsOf(readTranscript(dir), `${dir}/`);
    writeFileSync(join(to, "REPLY.md"), `${m.reply ?? "(no closing reply)"}\n`);
    writeFileSync(join(to, "metrics.json"), `${JSON.stringify({ task: "bench", model, ...m, reply: undefined }, null, 2)}\n`);
    writeFileSync(join(to, "transcript.jsonl.gz"), gzipSync(readFileSync(join(dir, "transcript.jsonl"))));
  }
  writeFileSync(join(to, "brief.txt"), `${briefFor(dir)}\n`);
  return to;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, model] = process.argv.slice(2);
  if (!model) { console.error("usage: node record.js <leg dir> <model>"); process.exitCode = 2; } else console.log(record(dir, model));
}
