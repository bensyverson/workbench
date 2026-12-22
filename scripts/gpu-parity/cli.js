// The GPU parity check from Node: `check` draws the recorded cases on the GPU (through sleepy) and holds the floats to the IR
// interpreter's reference with `wb gpu`; `faults` plants defects in the emitted GLSL and shows which the figure catches.
// A thin driver: the shader, the reference and every verdict are `wb gpu`'s (crates/wb-commands, crates/bench-gpu).

import { fileURLToPath } from "node:url";
import { CASES, FAULTS } from "./cases.js";
import { caseArgs, compareReadback, draw, findSleepy, findWb, gridLabel, jobOf, outsideFigure, parsePixel, probe, readbackBytes, rendererLine, runCases, runWb, programOf } from "./lib.js";

const USAGE = `gpu-parity: the browser parity check for Bench's GLSL, the GPU against the IR interpreter.

  check    [--json] [--passes <n>]
                      every recorded case (noise, lens, the fields sketches, an accumulating surface) over its param sets: GLSL within the
                      kit's figure of the interpreter. --passes <n> sums n passes in the accumulating cases (the interpreter's reference
                      is the mean of the shader over passes 0 to n - 1, VIEWS.md [gpu.accumulate]); a deterministic shader keeps the figure
  faults   [--json]   planted faults in the emitted GLSL (operator, constant, swizzle, rounding, ...): which the figure catches
  pixel <file.bench> --grid <n> --pixel <i>,<j> [--set <p>=<v>,...]...
                      one pixel: the interpreter's steps with their Bench spans beside the GPU's value (wb gpu --pixel)
  renderer            what WebGL reports for the page's context (vendor, renderer, float readback)

The figure is the kit's 1e-3 per color component with alpha exactly 1 (crates/bench-gpu/src/compare.rs); a case may override it
only with a stated reason (cases.js).
The GPU runs through \`sleepy\` (headless WebKit), which needs the sandbox off. \`wb\` is built with cargo, or named by $WB.
Exit codes: 0 all as expected, 1 a case is outside the figure / a fault went unexplained, 2 usage error or sleepy missing.`;

/** @param {string} text */
const worstLine = (text) => {
  const lines = text.split("\n");
  return lines.find((l) => l.startsWith("first alpha miss")) ?? lines.find((l) => l.startsWith("worst ")) ?? "";
};

/**
 * `--passes <n>` of a line: the number, undefined when it is not there, or an Error that says what is wrong.
 * @param {string[]} args
 * @returns {number | Error | undefined}
 */
function passesFlag(args) {
  const at = args.indexOf("--passes");
  if (at < 0) return undefined;
  const n = Number(args[at + 1]);
  return Number.isInteger(n) && n >= 1 && n <= 1_000_000 ? n : new Error("`--passes` needs a whole number of passes from 1 to 1000000");
}

/**
 * @param {string[]} args
 * @returns {number}
 */
function check(args) {
  const json = args.includes("--json");
  const p = probe();
  if (!p.ok) {
    console.error(`GPU half skipped: ${p.why}`);
    return 2;
  }
  const wb = findWb();
  const passes = passesFlag(args);
  if (passes instanceof Error) {
    console.error(`${passes.message}\n\n${USAGE}`);
    return 2;
  }
  const cases = CASES.map((c) => (c.passes !== undefined && passes !== undefined ? { ...c, passes } : c));
  const { renderer, results } = runCases(wb, p.sleepy, cases);
  if (json) console.log(JSON.stringify({ renderer, results: results.map((r) => ({ case: r.case.name, ok: r.ok, text: r.text })) }));
  else {
    console.log(rendererLine(p.renderer));
    for (const r of results) {
      const passes = r.case.passes === undefined ? "" : `, ${r.case.passes} passes`;
      console.log(`\n${r.case.name}  ${gridLabel(r.case.grid)}${passes}, ${r.case.sets.length} param sets (${r.case.sets.join("; ")})`);
      console.log(r.text.trimEnd());
    }
  }
  return results.every((r) => r.ok) ? 0 : 1;
}

/**
 * @param {string[]} args
 * @returns {number}
 */
function faults(args) {
  const json = args.includes("--json");
  const p = probe();
  if (!p.ok) {
    console.error(`GPU half skipped: ${p.why}`);
    return 2;
  }
  const wb = findWb();
  const c = CASES[CASES.length - 1];
  const shader = programOf(wb, c);
  /** @type {Array<{ id: string, glsl: string }>} */
  const planted = [{ id: "(control: no fault)", glsl: shader.glsl }];
  for (const f of FAULTS) planted.push({ id: f.id, glsl: f.plant(shader.glsl) });
  const drawn = draw(p.sleepy, planted.map((x) => jobOf(shader, x.glsl)));
  const rows = planted.map((x, i) => {
    const d = drawn.jobs[i];
    const fault = FAULTS.find((f) => f.id === x.id);
    if (d.error) return { id: x.id, kind: fault?.kind ?? "control", error: d.error, caught: false, escapes: fault?.escapes, text: "" };
    const r = compareReadback(wb, c, readbackBytes(d.sets));
    return { id: x.id, kind: fault?.kind ?? "control", error: null, caught: outsideFigure(r), escapes: fault?.escapes, text: r.text };
  });
  const [control, ...rest] = rows;
  const unexplained = rest.filter((r) => !r.caught && !r.escapes && !r.error);
  const wrongClaim = rest.filter((r) => r.caught && r.escapes);
  const broken = rest.filter((r) => r.error);
  const bad = control.caught || control.error !== null || unexplained.length > 0 || wrongClaim.length > 0 || broken.length > 0;
  if (json) console.log(JSON.stringify({ renderer: p.renderer, case: c.name, rows, ok: !bad }));
  else {
    console.log(rendererLine(p.renderer));
    console.log(`faults planted in the emitted GLSL of ${c.name} (${gridLabel(c.grid)}, ${c.sets.length} param sets); the interpreter's reference is unplanted\n`);
    for (const r of rows) {
      const control = r.kind === "control";
      const verdict = r.error
        ? `DID NOT RUN  ${r.error.split("\n")[0]}`
        : control
          ? r.caught ? `OUTSIDE THE FIGURE  ${worstLine(r.text)}` : "within the figure"
          : r.caught ? `caught   ${worstLine(r.text)}` : r.escapes ? "escaped (as recorded)" : "ESCAPED, unexplained";
      console.log(`${r.id.padEnd(24)} ${r.kind.padEnd(9)} ${verdict}`);
      if (!r.caught && r.escapes) console.log(`${" ".repeat(34)}why: ${r.escapes}`);
    }
    const caught = rest.filter((r) => r.caught).length;
    console.log(`\n${caught} of ${rest.length} faults caught; ${rest.filter((r) => !r.caught && r.escapes).length} escaped with a recorded reason.`);
    if (control.caught) console.log(`THE CONTROL FAILED: the unplanted shader is outside the figure.\n${control.text}`);
    for (const r of wrongClaim) console.log(`${r.id} was expected to escape but was caught: remove its reason in cases.js`);
    for (const r of unexplained) console.log(`${r.id} escaped with no recorded reason`);
  }
  return bad ? 1 : 0;
}

/**
 * The pixel debugger from Node: `wb gpu --pixel` for the interpreter's steps, with the GPU's value of that pixel read through sleepy
 * when it can run (the page reads the whole grid, as GPU_READ does; the verb picks the pixel out). Without sleepy the trace is
 * printed and the verb says the GPU value was not read.
 * @param {string[]} args
 * @returns {number}
 */
function pixel(args) {
  let parsed;
  try {
    parsed = parsePixel(args);
  } catch (e) {
    console.error(`${/** @type {Error} */ (e).message}\n\n${USAGE}`);
    return 2;
  }
  const wb = findWb();
  const more = ["--pixel", parsed.pixel];
  const p = probe();
  if (!p.ok) {
    const r = runWb(wb, [...caseArgs(parsed.case), ...more]);
    process.stdout.write(r.status === 0 ? r.stdout : "");
    if (r.status !== 0) console.error(r.stderr || r.stdout);
    console.error(`GPU value not read: ${p.why}`);
    return r.status === 0 ? 0 : 2;
  }
  const shader = programOf(wb, parsed.case);
  const drawn = draw(p.sleepy, [jobOf(shader)]);
  const d = drawn.jobs[0];
  if (d.error) {
    console.error(`the GPU did not draw ${parsed.case.file}: ${d.error}`);
    return 1;
  }
  const r = compareReadback(wb, parsed.case, readbackBytes(d.sets), more);
  console.log(rendererLine(p.renderer));
  process.stdout.write(r.text);
  return r.status === 0 ? 0 : r.status === 1 ? 1 : 2;
}

/** @returns {number} */
function renderer() {
  const sleepy = findSleepy();
  if (!sleepy) {
    console.error("`sleepy` is not installed (brew install bensyverson/tap/sleepy)");
    return 2;
  }
  const p = probe();
  if (!p.ok) {
    console.error(p.why);
    return 2;
  }
  console.log(rendererLine(p.renderer));
  return 0;
}

/**
 * @param {string[]} argv
 * @returns {number}
 */
export function main(argv) {
  const [verb, ...rest] = argv;
  switch (verb) {
    case "check":
      return check(rest);
    case "faults":
      return faults(rest);
    case "pixel":
      return pixel(rest);
    case "renderer":
      return renderer();
    default:
      console.error(USAGE);
      return verb === undefined || verb === "--help" || verb === "-h" ? 0 : 2;
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
