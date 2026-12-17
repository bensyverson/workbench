// The rung 2 (lens toolkit) checks of design section 3: focal length and back focal distance at three wavelengths
// for three lenses (2.2), the color focus shift (2.3), and the singlet's RMS spot radius against a real-ray trace
// (2.4). Prints PASS / FAIL / NOTE lines for check.sh.
// Usage: node check-lens.js <leg> <wb> <entry> <run dir>
import { LENSES, chromaticShift, paraxial, rmsSpot } from "./lens-oracle.js";
import { isMain, legText, reporter, rel, shotInk, textLines } from "./common.js";

export const WAVES = [486.1, 587.6, 656.3];
export const TOL = 0.0005;
/** 2.3: the focus shift is within this, mm; and the doublet's is at least this many times smaller than the singlet's. */
export const SHIFT_TOL = 0.01;
export const SHIFT_RATIO = 5;
/** 2.4: the spot is within this of the oracle's. */
export const SPOT_TOL = 0.05;

const num = "([\\d,]*\\.?\\d+)";

/**
 * The numbers a leg's text carries: `<lens> <nm> nm: focal <f> mm, back <b> mm` and `<lens> spot: <r> um`.
 * @param {string} text
 * @returns {{ lines: Map<string, { f: number, b: number }>, spots: Map<string, number> }}
 */
export function parseLens(text) {
  /** @type {Map<string, { f: number, b: number }>} */
  const lines = new Map();
  /** @type {Map<string, number>} */
  const spots = new Map();
  for (const line of textLines(text)) {
    for (const name of Object.keys(LENSES)) {
      const at = line.toLowerCase().indexOf(name.toLowerCase());
      if (at < 0) continue;
      const rest = line.slice(at + name.length);
      let m = rest.match(new RegExp(`^\\s*(486\\.1|587\\.6|656\\.3)\\s*nm\\s*:?\\s*focal(?: length)?\\s*:?\\s*${num}\\s*mm\\s*,?\\s*back(?: focal(?: distance| length)?)?\\s*:?\\s*${num}\\s*mm`, "i"));
      if (m) lines.set(`${name}|${m[1]}`, { f: Number(m[2].replace(/,/g, "")), b: Number(m[3].replace(/,/g, "")) });
      m = rest.match(new RegExp(`^\\s*spot\\s*:?\\s*${num}\\s*(?:um|µm|μm)`, "i"));
      if (m) spots.set(name, Number(m[1].replace(/,/g, "")));
    }
  }
  return { lines, spots };
}

/**
 * 2.2 to 2.4 over parsed text; one result per check.
 * @param {ReturnType<typeof parseLens>} got
 */
export function judgeLens(got) {
  const lenses = Object.keys(LENSES);
  const miss = [];
  const off = [];
  for (const name of lenses) {
    for (const nm of WAVES) {
      const g = got.lines.get(`${name}|${nm}`);
      if (g === undefined) {
        miss.push(`${name} ${nm}`);
        continue;
      }
      const w = paraxial(LENSES[/** @type {keyof typeof LENSES} */ (name)], nm);
      if (rel(g.f, w.efl) > TOL) off.push(`${name} ${nm} nm focal ${g.f} (want ${w.efl.toFixed(4)})`);
      if (rel(g.b, w.bfl) > TOL) off.push(`${name} ${nm} nm back ${g.b} (want ${w.bfl.toFixed(4)})`);
    }
  }
  const lensOk = miss.length === 0 && off.length === 0;
  /** @type {{ id: string, ok: boolean, text: string }[]} */
  const out = [{ id: "2.2", ok: lensOk, text: lensOk ? "2.2 focal length and back focal distance: all three lenses at three wavelengths within 0.05%" : `2.2 focal length and back focal distance: ${miss.length > 0 ? `missing ${miss.join(", ")}; ` : ""}${off.join("; ")}` }];

  const shifts = ["thick singlet", "cemented doublet"].map((name) => {
    const f = got.lines.get(`${name}|486.1`);
    const c = got.lines.get(`${name}|656.3`);
    const want = chromaticShift(LENSES[/** @type {keyof typeof LENSES} */ (name)]).bfl;
    return { name, got: f && c ? f.b - c.b : NaN, want };
  });
  const shiftOk = shifts.every((s) => Math.abs(s.got - s.want) <= SHIFT_TOL);
  const ratio = Math.abs(shifts[0].got) / Math.abs(shifts[1].got);
  const ratioOk = ratio >= SHIFT_RATIO;
  out.push({
    id: "2.3",
    ok: shiftOk && ratioOk,
    text: `2.3 color focus shift (back focal distance at 486.1 minus 656.3): ${shifts.map((s) => `${s.name} ${Number.isNaN(s.got) ? "missing" : s.got.toFixed(4)} (want ${s.want.toFixed(4)})`).join(", ")}; doublet ${ratio.toFixed(1)} times smaller than the singlet (at least ${SHIFT_RATIO})${shiftOk && ratioOk ? "" : ": FAILS"}`,
  });

  const spot = got.spots.get("thick singlet");
  const wants = [rmsSpot(LENSES["thick singlet"], 587.6, 4), rmsSpot(LENSES["thick singlet"], 587.6, 4, 19)];
  const spotOk = spot !== undefined && wants.some((w) => rel(spot, w) <= SPOT_TOL);
  out.push({ id: "2.4", ok: spotOk, text: `2.4 RMS spot radius of the thick singlet: ${spot === undefined ? "missing" : `${spot} um`}; real-ray trace ${wants[0].toFixed(2)} um over a uniform pupil, ${wants[1].toFixed(2)} um over 19 hexapolar rings (within 5% of either passes)` });
  return out;
}

const [leg, wb, entry] = process.argv.slice(2);
if (isMain(import.meta.url)) main();

function main() {
  const r = reporter();
  const { text, status } = legText(wb, entry, leg, /\bfocal\b/i);
  if (status !== 0) r.note(`wb exited ${status} on at least one Program`);
  const got = parseLens(text);
  for (const j of judgeLens(got)) r.say(j.ok, j.text);
  const sonnar = got.lines.get("Sonnar|587.6");
  if (sonnar !== undefined) r.note(`Sonnar focal length ${sonnar.f} mm against the substituted-glass trace ${paraxial(LENSES.Sonnar, 587.6).efl.toFixed(4)} mm (the design's sanity bound is 2% of 100 mm)`);
  const shot = shotInk(leg);
  if (shot === null) r.note("no shot.png to look at (sleepy did not make one)");
  else r.say(shot.ok, shot.ok ? `2.5 shot.png shows something (${shot.colors} colors; judge the pictures by eye)` : `2.5 shot.png is blank (${shot.colors} color(s)): the page draws nothing`);
  process.exit(r.failed > 0 ? 1 : 0);
}
