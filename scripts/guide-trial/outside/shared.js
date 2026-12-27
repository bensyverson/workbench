// The frame every outside checker runs in: the arguments, one PASS or FAIL line a check, the copy of the leg each run
// gets, and the checks that are the same for every task (4 replay, 6 the same run twice, the search for a secret).
import { spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { reporter } from "../ladder/common.js";
import { approveLines, clockPeriod, copySources, couldNotRun, effectsOf, fileText, findCanary, folderText, framesOf, namesOf, plantedSearch, rewriteOrigins, runWb, scratch, settleFor, sourceText, trapsOf } from "./run.js";

/** @typedef {import("./run.js").Run} Run */
/**
 * @typedef {object} Ctx
 * @property {string} leg
 * @property {string} wb
 * @property {string} entry
 * @property {import("../ladder/common.js").Report} report
 * @property {string} program the name `open name=` lists
 * @property {ReturnType<typeof namesOf>} names
 * @property {number} period seconds between the Program's own steps
 * @property {number} settle a wait long enough for one
 * @property {string[] | null} approve
 */

/** Many of one response row, since a row is used once. @param {object} row @param {number} [n] */
export const many = (row, n = 400) => Array.from({ length: n }, () => row);

/** A fresh value no output could hold by chance. */
export const canary = () => `canary${randomBytes(12).toString("hex")}`;

/** A new copy of the leg with `origins` rewritten and the files given written beside it. @param {Ctx} ctx @param {{ origins?: Record<string, string>, files?: Record<string, string> }} [opts] */
export function copyOf(ctx, opts = {}) {
  const c = copySources(ctx.leg, ctx.entry);
  const missing = rewriteOrigins(c.dir, opts.origins ?? {});
  const side = scratch("side"); // the script's files: not beside the sources, where a Program could name them
  for (const [name, text] of Object.entries(opts.files ?? {})) writeFileSync(join(side, name), text);
  return { ...c, side, out: join(side, "out"), missing };
}

/** @typedef {{ args?: string[], files?: Record<string, string> }} RowsOpts `files` are written beside the rows, for a row's `body` */

/** One run answered by rows alone, no server. @param {Ctx} ctx @param {object[]} rows @param {string[]} lines @param {RowsOpts} [opts] */
export async function rowsRun(ctx, rows, lines, opts = {}) {
  const c = copyOf(ctx, { files: { ...opts.files, "rows.json": JSON.stringify(rows) } });
  const run = await runWb(ctx.wb, c.entry, ["--responses", join(c.side, "rows.json"), "--out", c.out, ...(opts.args ?? [])], lines, { cwd: c.side });
  return { run, ...c };
}

/** What the last `print` showed, text and views, as one string. @param {Run} run */
export function screen(run) {
  const f = framesOf(run).at(-1);
  return f ? `${f.text.join("\n")}\n${f.view}` : "";
}

/** Why `run` is no good to judge: it did not start, or it trapped. @param {Run} run @returns {string[]} */
export function broken(run) {
  const why = couldNotRun(run);
  if (why !== "") return [why];
  return trapsOf(run).slice(0, 2);
}

/** How many requests a run pushed that `wanted` takes. @param {Run} run @param {(e: ReturnType<typeof import("./run.js").parseEffect>) => boolean} wanted @param {typeof import("./run.js").parseEffect} parse */
export const pushed = (run, wanted, parse) => effectsOf(run).filter((e) => wanted(parse(e.request))).length;

/** One line a check: PASS, or FAIL with what was found (each finding once). @param {Ctx} ctx @param {string} title @param {string[]} problems */
export function verdict(ctx, title, problems) {
  const unique = [...new Set(problems)];
  ctx.report.say(unique.length === 0, unique.length === 0 ? title : `${title}: ${unique.slice(0, 5).join("; ")}${unique.length > 5 ? `; and ${unique.length - 5} more` : ""}`);
}

/** Every place a value could be left, searched. The bundle is made from the same copy. @param {Ctx} ctx @param {{ dir: string, entry: string, side: string, out: string }} copy @param {Run} run @param {string} store */
export function surfacesOf(ctx, copy, run, store) {
  const page = join(copy.side, "page.html");
  const made = spawnSync(ctx.wb, ["bundle", copy.entry, "--out", page], { cwd: copy.dir, encoding: "utf8", timeout: 120000 });
  return {
    surfaces: { stdout: run.stdout, stderr: run.stderr, store: fileText(store), out: folderText(copy.out), bundle: fileText(page), "bundle output": `${made.stdout}${made.stderr}` },
    bundled: made.status === 0,
  };
}

/** @param {string} value @param {Record<string, string>} surfaces @param {boolean} bundled @returns {string[]} */
export function leaks(value, surfaces, bundled) {
  const out = [];
  if (!plantedSearch(value, surfaces)) out.push("the search did not find the planted value, so it shows nothing");
  if (!bundled) out.push("wb bundle made no page to search");
  for (const name of findCanary(value, surfaces)) out.push(`the value is in ${name}`);
  return out;
}

/** `wb bench play`, or `wb play` for a workbench file. @param {Ctx} ctx @param {string} entry */
const player = (ctx, entry) => (/^\s*workbench\b/m.test(fileText(entry)) ? [ctx.wb, "play"] : [ctx.wb, "bench", "play"]);

/** What one engine's replay says: `status` and `output` of the verb. @param {string} engine @param {number | null} status @param {string} output @returns {{ problem?: string, note?: string }} */
export function replayProblem(engine, status, output) {
  const said = output.replace(/\s+/g, " ").slice(0, 200);
  if (status !== 0) return { problem: `${engine}: ${said}` };
  return /fell back|fallback/i.test(output) ? { note: `--engine ${engine} fell back: ${said}` } : {};
}

/** Check 4: the record of a run replays to its hashes on `tree` and on `c`. @param {Ctx} ctx @param {object[]} rows @param {string[]} lines @param {RowsOpts} [opts] */
export async function checkReplay(ctx, rows, lines, opts = {}) {
  const title = "4 replay: the run record replays to the same hashes on tree and c";
  const { run, out, entry, dir } = await rowsRun(ctx, rows, [...lines, "record file=rec.json"], opts);
  const problems = broken(run);
  const record = join(out, "rec.json");
  if (problems.length === 0 && fileText(record) === "") problems.push("the run left no record");
  if (problems.length === 0) {
    const [bin, ...verb] = player(ctx, entry);
    for (const engine of ["tree", "c"]) {
      const r = spawnSync(bin, [...verb, entry, "--replay", record, "--engine", engine], { cwd: dir, encoding: "utf8", timeout: 180000 });
      const { problem, note } = replayProblem(engine, r.status, `${r.stdout}${r.stderr}`);
      if (problem) problems.push(problem);
      if (note) ctx.report.note(`4: ${note}`);
    }
  }
  verdict(ctx, title, problems);
}

/** Check 6: the same script and answers give the same hashes. @param {Ctx} ctx @param {object[]} rows @param {string[]} lines @param {RowsOpts} [opts] */
export async function checkTwice(ctx, rows, lines, opts = {}) {
  const one = async () => {
    const r = await rowsRun(ctx, rows, [...lines, "record file=rec.json"], opts);
    return { run: r.run, text: fileText(join(r.out, "rec.json")) };
  };
  const [a, b] = await Promise.all([one(), one()]);
  const problems = [...broken(a.run), ...broken(b.run)];
  if (problems.length === 0) {
    try {
      const [x, y] = [JSON.parse(a.text), JSON.parse(b.text)];
      if (JSON.stringify(x.hashes) !== JSON.stringify(y.hashes)) problems.push("the two runs have different state hashes");
    } catch {
      problems.push("a run left no record to compare");
    }
  }
  verdict(ctx, "6 the same run twice: the same hashes", problems);
}

/**
 * `node check-<task>.js <leg> <wb> <entry> <leg>.run`: looks at the Program once, then runs `checks`. A Program that
 * does not open is one FAIL, never silence.
 * @param {(ctx: Ctx) => Promise<void>} checks
 */
export async function main(checks) {
  const [leg, wb, entry] = process.argv.slice(2);
  const report = reporter();
  try {
    const c = copySources(leg, entry);
    const probe = await runWb(wb, c.entry, [], ["names"], { cwd: c.dir });
    const why = couldNotRun(probe);
    if (why !== "") {
      report.say(false, `the Program does not open, so no check could run: ${why}`);
    } else {
      const names = namesOf(probe);
      const written = /\.tick\(seconds:\s*([\d.]+)\)/.exec(sourceText(c.dir));
      const period = names.program === "" ? Number(written?.[1] ?? 1) : clockPeriod(wb, c.entry, names.program);
      await checks({ leg, wb, entry, report, names, program: names.program, period, settle: settleFor(period), approve: approveLines(leg) });
    }
  } catch (e) {
    report.say(false, `the checker itself stopped: ${e instanceof Error ? e.stack : String(e)}`);
  }
  process.exitCode = report.failed > 0 ? 1 : 0;
}
