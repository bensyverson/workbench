// The headless side: the page `wb bundle` writes for a fixture, and what `wb run` answers when a press is aimed at each sample
// point. `wb run` is given one script (a `press view=<pane> at=<x>,<y>` and a `print pane=readout` for each point); the readout
// says how many presses the run has heard and which control the last reached (scene.js), so a press that reached nothing is
// told from one that reached the same control twice.

import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { ROOT as REPO } from "../page.js";
import { NONE, titleOf } from "./scene.js";

const run = promisify(execFile);

/** @typedef {string} Answer what a point's press reached: a control's title (`e3`), or `none` */

/**
 * @typedef {{ x: number, y: number }} Point a point in CSS pixels from the svg's top left
 * @typedef {{ id: string, at: Point, label: string }} Landed a control `names` offers, and the point it says hits it
 * @typedef {{ id: string, why: string }} Refusal an element `names` says cannot be pressed, with the reason
 * @typedef {{ landed: Landed[], refused: Refusal[] }} Names
 */

/** @param {Point} p @returns {string} */
export const keyOf = (p) => `${p.x},${p.y}`;

/**
 * The `wb run` script for `points` (CSS pixels): a press and a readout each. `at=` is in the view's own units: for a framed view,
 * its frame's, so a pixel is `1 / unit` of one.
 * @param {string} pane the view the presses go to
 * @param {string} readout the view that says what was heard
 * @param {readonly Point[]} points
 * @param {number} unit pixels to a unit of `at=`
 * @returns {string}
 */
export function script(pane, readout, points, unit) {
  return points.map((p) => `press view="${pane}" at=${p.x / unit},${p.y / unit}\nprint pane=${readout}\n`).join("");
}

/** The code of a press at a point no element listens to: the core's answer for a point that no control takes. */
export const NOTHING_LISTENS = "WB030";

/**
 * The control a readout names: `n=<presses> last=<id>`, read against the count before it.
 * @param {string} line the readout's row, `<div>n=3 last=7</div>`
 * @param {number} before how many presses the run had heard
 * @returns {{ n: number, answer: Answer }}
 */
export function readAnswer(line, before) {
  const m = /n=(\d+) last=(-?\d+)/.exec(line);
  if (!m) throw new Error(`wb run: the readout is not "n=<count> last=<id>": ${JSON.stringify(line)}`);
  const n = Number(m[1]);
  if (n === before) return { n, answer: NONE };
  if (n !== before + 1) throw new Error(`wb run: one press was heard ${n - before} times (${JSON.stringify(line)})`);
  return { n, answer: titleOf(Number(m[2])) };
}

/**
 * What one `wb run --json` printed for `points`: the controls `names` offers and its refusals, and the answers in order up to
 * the first press the run refused (nothing listens there: that point's answer is `none`, and the lines after it did not run, so
 * the caller starts again after it).
 * @param {string} stdout
 * @param {number} count how many points the run was given
 * @returns {{ names: Names, answers: Answer[] }}
 */
export function parseRun(stdout, count) {
  /** @type {Names} */
  const names = { landed: [], refused: [] };
  /** @type {Answer[]} */
  const answers = [];
  let heard = 0;
  let pressed = false;
  let first = true;
  for (const text of stdout.split("\n")) {
    if (!text.startsWith("{")) continue;
    const out = JSON.parse(text);
    if (out.command === undefined) continue; // the summary object
    const command = String(out.command);
    if (first) {
      first = false;
      for (const row of out.rows ?? []) {
        if (row.kind !== "name" || row.of !== "element") continue;
        const landed = /^at (-?[\d.]+),(-?[\d.]+) label "(e\d+)"/.exec(row.about);
        if (landed) names.landed.push({ id: landed[3], at: { x: Number(landed[1]), y: Number(landed[2]) }, label: landed[3] });
        else names.refused.push({ id: /label "(e\d+)"/.exec(row.about)?.[1] ?? String(row.line), why: String(row.about) });
      }
      continue;
    }
    if (command.startsWith("press ")) {
      if (out.status === "ok") pressed = true;
      else if (out.status === "error" && out.error?.code === NOTHING_LISTENS) {
        answers.push(NONE);
        break;
      } else throw new Error(`wb run: ${command} was ${out.status}: ${JSON.stringify(out.error ?? out)}`);
    } else if (command.startsWith("print ") && pressed) {
      const row = (out.rows ?? []).find((/** @type {{ kind: string }} */ r) => r.kind === "view");
      const read = readAnswer(row?.line ?? "", heard);
      heard = read.n;
      answers.push(read.answer);
      pressed = false;
    }
  }
  if (answers.length === 0 && count > 0) throw new Error("wb run answered no point");
  return { names, answers };
}

/** @typedef {{ file: string, packages?: readonly string[], pane: string, readout: string, unit: number }} Where the Program `wb run` opens, the pane pressed and the one read back */

/** How many points one `wb run` script holds: a refused press ends its script and the lines after it print as cascaded, so a long one is slow. */
const CHUNK = 40;
/** How many `wb run` processes are alive at once. */
const PROCESSES = 6;

/**
 * One chunk: the script, again after each press that nothing listens to (the run refused it and ended).
 * @param {string} wb
 * @param {Where} f
 * @param {readonly Point[]} points
 * @returns {Promise<{ names: Names, answers: Answer[] }>}
 */
async function chunkAnswers(wb, f, points) {
  const args = ["run", f.file, ...(f.packages ?? []).flatMap((p) => ["--package", p]), "--json"];
  /** @type {Answer[]} */
  const answers = [];
  /** @type {Names | null} */
  let names = null;
  do {
    const rest = points.slice(answers.length);
    const child = run(wb, args, { cwd: REPO, maxBuffer: 1 << 28 });
    child.child.stdin?.end(script(f.pane, f.readout, rest, f.unit));
    // a refused press makes the exit status 1: the answer is still on stdout
    const stdout = await child.then((r) => r.stdout, (/** @type {{ stdout?: string }} */ e) => {
      if (typeof e.stdout !== "string" || e.stdout === "") throw e;
      return e.stdout;
    });
    const got = parseRun(stdout, rest.length);
    names ??= got.names;
    answers.push(...got.answers);
  } while (answers.length < points.length);
  return { names, answers };
}

/**
 * `names` (the run's own addressable elements) and the answer at each point.
 * @param {string} wb
 * @param {Where} f
 * @param {readonly Point[]} points
 * @returns {Promise<{ names: Names, answers: Map<string, Answer> }>}
 */
export async function coreAnswers(wb, f, points) {
  /** @type {Point[][]} */
  const chunks = [];
  for (let i = 0; i < points.length; i += CHUNK) chunks.push(points.slice(i, i + CHUNK));
  if (chunks.length === 0) chunks.push([]);
  /** @type {{ names: Names, answers: Answer[] }[]} */
  const done = new Array(chunks.length);
  let next = 0;
  const worker = async () => {
    for (let i = next++; i < chunks.length; i = next++) done[i] = await chunkAnswers(wb, f, chunks[i]);
  };
  await Promise.all(Array.from({ length: Math.min(PROCESSES, chunks.length) }, worker));
  /** @type {Map<string, Answer>} */
  const answers = new Map();
  chunks.forEach((c, i) => c.forEach((p, j) => answers.set(keyOf(p), done[i].answers[j])));
  return { names: done[0].names, answers };
}

/**
 * The single-file page `wb bundle` writes for the fixture (its core is the one this `wb` holds).
 * @param {string} wb
 * @param {{ file: string, packages?: readonly string[] }} f
 * @returns {Promise<string>}
 */
export async function bundlePage(wb, f) {
  const dir = mkdtempSync(join(tmpdir(), "hit-bundle-"));
  try {
    const out = join(dir, "page.html");
    await run(wb, ["bundle", f.file, ...(f.packages ?? []).flatMap((p) => ["--package", p]), "--out", out], { cwd: REPO, maxBuffer: 1 << 28 });
    return readFileSync(out, "utf8");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * Writes a Program's text to a temporary file for `wb`, and hands back the path and a way to delete it.
 * @param {string} name
 * @param {string} text
 * @returns {{ file: string, dispose: () => void }}
 */
export function writeProgram(name, text) {
  const dir = mkdtempSync(join(tmpdir(), "hit-fixture-"));
  const file = join(dir, `${name}.bench`);
  writeFileSync(file, text);
  return { file, dispose: () => rmSync(dir, { recursive: true, force: true }) };
}
