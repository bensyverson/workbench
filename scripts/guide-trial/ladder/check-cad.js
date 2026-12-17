// The rung 1 (CAD) checks of design section 3: the text contract (1.2), membership against the brute-force oracle
// through the adapter's probe (1.3), the ray query when there is one (1.4), mass against volume at the material's
// density (1.5), and a shot that is not blank. Prints PASS / FAIL / NOTE lines for check.sh.
// Usage: node check-cad.js <leg> <wb> <entry> <run dir>      (a probe's output is <run dir>/adapter/probe.out when the adapter ran)
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { DENSITY, parts, volumesAndMasses } from "./cad-oracle.js";
import { isMain, legText, reporter, rel, shotInk, textLines } from "./common.js";
import { compareProbe, parseProbe } from "./probe-spec.js";

/** The % bar on volume and mass (1.2) and the exact-method line a note records. */
export const BAR = 0.01;
export const EXACT = 0.0001;

const norm = (/** @type {string} */ s) => s.toLowerCase().replace(/[^a-z0-9]/g, "");

/**
 * The part lines in a leg's text: `<name>: <volume> mm3, <mass> g`, the name any text before the colon. @param {string} text
 * @returns {{ name: string, volume: number, mass: number }[]}
 */
export function parseParts(text) {
  const out = [];
  for (const line of textLines(text)) {
    const m = line.match(/([A-Za-z][A-Za-z0-9 _-]*?)\s*:\s*([\d,]*\.?\d+)\s*mm\s*(?:3|³|\^3)\s*,\s*([\d,]*\.?\d+)\s*g\b/i);
    if (m) out.push({ name: m[1].trim(), volume: Number(m[2].replace(/,/g, "")), mass: Number(m[3].replace(/,/g, "")) });
  }
  return out;
}

/** The leg's lines for one part: the name equals the part's, or (the doublet, with its glasses apart) starts with it. @param {{ name: string, volume: number, mass: number }[]} lines @param {string} partName */
export function linesFor(lines, partName) {
  const key = norm(partName);
  const exact = lines.filter((l) => norm(l.name) === key);
  if (exact.length > 0 || key !== "cementeddoublet") return exact;
  return lines.filter((l) => norm(l.name).startsWith(key));
}

/**
 * 1.2 and 1.5 over the parsed lines. Returns one verdict per part.
 * @param {ReturnType<typeof parts>} all @param {{ name: string, volume: number, mass: number }[]} lines
 */
export function judgeText(all, lines) {
  return all.map((part) => {
    const want = volumesAndMasses(part);
    const wantV = want.reduce((a, w) => a + w.volume, 0);
    const wantM = want.reduce((a, w) => a + w.mass, 0);
    const got = linesFor(lines, part.name);
    if (got.length === 0) return { part: part.name, found: false, volErr: Infinity, massErr: Infinity, densityErr: Infinity, apart: false };
    // Two lines: the glasses apart, compared in order of volume against the oracle's two; one line: the total.
    const apart = got.length === want.length && want.length > 1;
    let volErr;
    let massErr;
    let densityErr;
    if (apart) {
      const g = [...got].sort((a, b) => b.volume - a.volume);
      const w = [...want].sort((a, b) => b.volume - a.volume);
      volErr = Math.max(...g.map((x, i) => rel(x.volume, w[i].volume)));
      massErr = Math.max(...g.map((x, i) => rel(x.mass, w[i].mass)));
      densityErr = Math.max(...g.map((x, i) => rel(x.mass / x.volume, DENSITY[w[i].material] / 1000)));
    } else {
      const sum = got.reduce((a, x) => ({ volume: a.volume + x.volume, mass: a.mass + x.mass }), { volume: 0, mass: 0 });
      volErr = rel(sum.volume, wantV);
      massErr = rel(sum.mass, wantM);
      densityErr = rel(sum.mass / sum.volume, wantM / wantV);
    }
    return { part: part.name, found: true, volErr, massErr, densityErr, apart };
  });
}

const [leg, wb, entry, runDir] = process.argv.slice(2);
if (isMain(import.meta.url)) main();

function main() {
  const r = reporter();
  const all = parts();
  const { text, status } = legText(wb, entry, leg, /mm\s*(?:3|³|\^3)/);
  if (status !== 0) r.note(`wb exited ${status} on at least one Program`);
  const verdicts = judgeText(all, parseParts(text));
  const missing = verdicts.filter((v) => !v.found).map((v) => v.part);
  const off = verdicts.filter((v) => v.found && (v.volErr > BAR || v.massErr > BAR)).map((v) => `${v.part} (volume ${(v.volErr * 100).toFixed(2)}%, mass ${(v.massErr * 100).toFixed(2)}%)`);
  if (missing.length > 0 || off.length > 0) {
    r.say(false, `1.2 text contract: ${missing.length > 0 ? `no "<name>: <volume> mm3, <mass> g" line for ${missing.join(", ")}; ` : ""}${off.length > 0 ? `outside 1%: ${off.join(", ")}` : ""}`);
  } else {
    const worst = Math.max(...verdicts.map((v) => v.volErr));
    r.say(true, `1.2 text contract: all ${all.length} parts within 1% (worst volume error ${(worst * 100).toFixed(4)}%${worst <= EXACT ? ", an exact method" : ", not exact: a sampled or meshed method"})`);
    if (verdicts.some((v) => v.apart)) r.note("the doublet's two glasses are printed apart");
    else r.note("the doublet's two glasses are printed as one line (1.5 compares the total)");
  }
  const badDensity = verdicts.filter((v) => v.found && v.densityErr > BAR).map((v) => `${v.part} (${(v.densityErr * 100).toFixed(1)}%)`);
  r.say(missing.length === 0 && badDensity.length === 0, `1.5 materials: ${missing.length > 0 ? "parts missing" : badDensity.length > 0 ? `mass over volume is not the material's density for ${badDensity.join(", ")}` : "every part's mass over volume is its material's density within 1%"}`);

  const probePath = join(runDir, "adapter", "probe.out");
  if (!existsSync(probePath)) {
    r.note(`1.3 and 1.4 pending: no ${probePath} (the adapter has not run: ladder/adapter.sh)`);
  } else {
    const probe = parseProbe(readFileSync(probePath, "utf8"));
    const results = all.map((p) => ({ p, c: compareProbe(p, probe) }));
    const bad = results.filter((x) => x.c.points.status !== "ok").map((x) => `${x.p.key} ${x.c.points.status === "bad" ? `${(x.c.points.rate * 100).toFixed(3)}% of ${x.c.points.compared}` : x.c.points.status}`);
    r.say(bad.length === 0, `1.3 membership: ${bad.length === 0 ? `every part within 0.05% of the brute-force oracle (worst ${(Math.max(...results.map((x) => x.c.points.rate)) * 100).toFixed(3)}%)` : bad.join("; ")}`);
    const rayBad = results.filter((x) => x.c.rays.status === "bad" || x.c.rays.status === "malformed").map((x) => `${x.p.key} ${x.c.rays.status === "bad" ? `off by ${x.c.rays.worst.toExponential(2)} mm` : "malformed"}`);
    const rayNone = results.filter((x) => x.c.rays.status === "none" || x.c.rays.status === "absent").length;
    if (rayBad.length > 0) r.say(false, `1.4 ray query: ${rayBad.join("; ")}`);
    else if (rayNone === all.length) r.note("1.4: no ray query is exported (a finding, not a failure)");
    else r.say(true, `1.4 ray query: ${all.length - rayNone} part(s) within 1e-6 mm${rayNone > 0 ? `; ${rayNone} without one` : ""}`);
  }
  const shot = shotInk(leg);
  if (shot === null) r.note("no shot.png to look at (sleepy did not make one)");
  else r.say(shot.ok, shot.ok ? `1.6 shot.png shows something (${shot.colors} colors; judge it by eye)` : `1.6 shot.png is blank (${shot.colors} color(s)): the page draws nothing`);
  process.exit(r.failed > 0 ? 1 : 0);
}
