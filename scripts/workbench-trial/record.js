// Records one finished leg, and measures a massage:
//   node scripts/workbench-trial/record.js <leg dir> <form> <model> [<record dir>]
//   node scripts/workbench-trial/record.js --massage <record dir> <massaged workbench.js>
// The first copies the hand-in (workbench.js, REPORT.md), log.jsonl and wall.txt, gzips the transcript, checks the
// hand-in once more and writes check.txt, metrics.json (the Lens Bench trial's metrics, plus the form, the model, the
// final check and the checker runs along the way) and REPLY.md. The record goes to runs/<date>-<form>-<model> unless a
// folder is named. The second checks a hand-in the integrator repaired, in a fresh leg folder of the record's form,
// and writes massage.json: the lines added and removed against the hand-in. The size of the massage is a finding.

import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { fileURLToPath, pathToFileURL } from "node:url";
import { readTranscript, metricsOf } from "../lens-trial/metrics.js";
import { checkLeg, FILE } from "./checker/leg.js";
import { setupLeg, FORMS } from "./setup.js";

/** @typedef {import("./setup.js").Form} Form */

const RUNS = fileURLToPath(new URL("./runs", import.meta.url));

/** The lines only in `b` (added) and only in `a` (removed), by the longest common subsequence of lines. @param {string} a @param {string} b */
export function lineDiff(a, b) {
  const x = a.trimEnd().split("\n"), y = b.trimEnd().split("\n");
  const lcs = Array.from({ length: x.length + 1 }, () => new Array(y.length + 1).fill(0));
  for (let i = x.length - 1; i >= 0; i--) for (let j = y.length - 1; j >= 0; j--) lcs[i][j] = x[i] === y[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
  return { added: y.length - lcs[0][0], removed: x.length - lcs[0][0], before: x.length, after: y.length };
}

/** A check's result as the checker prints it. @param {Awaited<ReturnType<typeof checkLeg>>} r */
const printed = (r) => [...r.diagnostics.map((d) => `${d.file}:${d.line}: ${d.code}${d.severity === "warning" ? " (warning)" : ""} ${d.message}${d.fix ? `\n  fix: ${d.fix}` : ""}`), ...r.notes.map((n) => `note: ${n}`), r.ok ? "no violations" : `${r.diagnostics.filter((d) => d.severity === "error").length} violations`].join("\n");

/** The checker runs a leg made, from its log: when, whether clean, and the codes. @param {string} dir */
export function checkerRuns(dir) {
  const path = join(dir, "log.jsonl");
  if (!existsSync(path)) return [];
  return readFileSync(path, "utf8").split("\n").filter((l) => l.trim()).map((l) => { const e = JSON.parse(l); return { time: e.time, ok: e.ok, codes: e.codes, problem: e.problem }; });
}

/**
 * Records a leg. `to` is made; a record already there is refused.
 * @param {string} from  the leg's folder @param {Form} form @param {string} model @param {string} to
 */
export async function recordLeg(from, form, model, to) {
  if (existsSync(join(to, "metrics.json"))) throw new Error(`record: ${to} already holds a record`);
  mkdirSync(to, { recursive: true });
  for (const f of [FILE, "REPORT.md", "log.jsonl", "wall.txt", "stderr.txt"]) if (existsSync(join(from, f))) cpSync(join(from, f), join(to, f));
  const check = await checkLeg(from, form);
  writeFileSync(join(to, "check.txt"), `${printed(check)}\n`);
  const hasTranscript = existsSync(join(from, "transcript.jsonl"));
  if (hasTranscript) writeFileSync(join(to, "transcript.jsonl.gz"), gzipSync(readFileSync(join(from, "transcript.jsonl"))));
  const m = hasTranscript ? metricsOf(readTranscript(from), from) : null;
  const wall = existsSync(join(from, "wall.txt")) ? readFileSync(join(from, "wall.txt"), "utf8").trim().split("\n").map(Number) : [];
  const runs = checkerRuns(from);
  const metrics = {
    form, model, finished: check.ok, outside: m?.outside ?? null, violations: check.diagnostics.filter((d) => d.severity === "error").map((d) => d.code),
    wallSeconds: wall.length === 2 ? wall[1] - wall[0] : null, cost: m?.cost ?? null, turns: m?.turns ?? null,
    checkerRuns: runs.length, firstCleanRun: runs.findIndex((r) => r.ok) + 1 || null, codesAlongTheWay: runs.map((r) => r.codes),
    lines: existsSync(join(from, FILE)) ? readFileSync(join(from, FILE), "utf8").trimEnd().split("\n").length : null,
    measured: check.measured, transcript: m,
  };
  writeFileSync(join(to, "metrics.json"), `${JSON.stringify(metrics, null, 2)}\n`);
  writeFileSync(join(to, "REPLY.md"), `*The leg's closing reply, from its transcript, saved by the integrator.*\n\n${m?.reply ?? "(no reply: the leg ended without a result line)"}\n`);
  return metrics;
}

/**
 * A massage's size: the repaired file checked in a fresh leg folder of the record's form, and its line diff against the hand-in.
 * @param {string} record  the record's folder @param {string} massaged  the repaired workbench.js
 */
export async function massageOf(record, massaged) {
  const { form } = JSON.parse(readFileSync(join(record, "metrics.json"), "utf8"));
  const handIn = existsSync(join(record, FILE)) ? readFileSync(join(record, FILE), "utf8") : "";
  const text = readFileSync(massaged, "utf8");
  const dir = mkdtempSync(join(tmpdir(), "workbench-trial-massage-"));
  try {
    await setupLeg(dir, form);
    writeFileSync(join(dir, FILE), text);
    if (existsSync(join(record, "REPORT.md"))) cpSync(join(record, "REPORT.md"), join(dir, "REPORT.md"));
    const check = await checkLeg(dir, form);
    const out = { form, ...lineDiff(handIn, text), clean: check.ok, violations: check.diagnostics.filter((d) => d.severity === "error").map((d) => d.code) };
    writeFileSync(join(record, "massage.json"), `${JSON.stringify(out, null, 2)}\n`);
    cpSync(massaged, join(record, "workbench.massaged.js"));
    return out;
  } finally { rmSync(dir, { recursive: true, force: true }); }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  const usage = () => { console.error("usage: node scripts/workbench-trial/record.js <leg dir> <glue | dialect> <model> [<record dir>]\n       node scripts/workbench-trial/record.js --massage <record dir> <massaged workbench.js>"); process.exit(2); };
  if (args[0] === "--massage") {
    if (args.length !== 3) usage();
    console.log(JSON.stringify(await massageOf(args[1], args[2]), null, 2));
  } else {
    const [from, form, model, to] = args;
    if (!from || !model || !FORMS.includes(/** @type {Form} */ (form))) usage();
    const dir = to ?? join(RUNS, `${new Date().toISOString().slice(0, 10)}-${form}-${model}`);
    const m = await recordLeg(from, /** @type {Form} */ (form), model, dir);
    console.log(`recorded ${from} in ${dir}: finished ${m.finished}, ${m.wallSeconds} s, $${m.cost}, ${m.checkerRuns} checker runs`);
  }
}
