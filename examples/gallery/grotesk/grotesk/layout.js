// Setting text in the glyphs: positions with kerning and tracking, the scale that fits a line, and the handles
// (dials) that sit where the number they drive shows: x-height on its guide, stem beside a stem, and so on.
import { WORD_W, SPEC_W, SPEC_LINES, SPEC_PITCH, SPEC_FIRST, LEADING, STAND_IN_FAMILY } from "./consts.js";

export const kernMap = (record) => new Map(record.kern.map((k) => [k.pair, k.value]));

const r1 = (v) => Math.round(v * 10) / 10;

/** The width table a text setter takes: printable ASCII, each advance tracked as setLine spaces it, kerning left out. */
export function metricsOf(F, glyphs, vals) {
  const advances = new Map(glyphs.map((g) => [g.ch, g.adv]));
  const width = (adv) => r1(Math.max(0, adv + F.track));
  const fallback = width(glyphs[0].adv);
  const top = Math.max(vals.ascender, vals.capHeight);
  const body = top - vals.descender;
  const line = body * LEADING;
  return {
    advance: Array.from({ length: 95 }, (_, i) => {
      const adv = advances.get(String.fromCharCode(32 + i));
      return adv === undefined ? fallback : width(adv);
    }),
    line: r1(line),
    ascent: r1(top + (line - body) / 2),
    fallback,
    family: STAND_IN_FAMILY,
  };
}

/** One line of text: each character's glyph index and origin, a character the face lacks drawn as .notdef (index 0). */
export function setLine(text, glyphs, kern, track) {
  const index = new Map(glyphs.map((g, i) => [g.ch, i]));
  const items = [];
  let x = 0;
  let prev = null;
  for (const ch of Array.from(text)) {
    const known = ch !== "" && index.has(ch);
    const g = known ? index.get(ch) : 0;
    if (prev !== null) x += kern.get(prev + ch) ?? 0;
    items.push({ g, x, missing: !known });
    x += glyphs[g].adv + track;
    prev = ch;
  }
  return { items, width: items.length === 0 ? 0 : x - track };
}

/** The specimen's lines as one list, each item on a row, and the scale that fits the widest line. */
export function setSpecimen(glyphs, kern, track) {
  const lines = SPEC_LINES.map((t) => setLine(t, glyphs, kern, track));
  const fit = Math.min(1, SPEC_W / Math.max(...lines.map((l) => l.width)));
  const spec = [];
  lines.forEach((l, row) => l.items.forEach((it) => spec.push({ g: it.g, x: it.x, y: SPEC_FIRST + row * SPEC_PITCH, missing: it.missing })));
  return { spec, fit };
}

// Letters whose geometry a handle can sit on.
const LEFT_STEM = "bdhiklmnpruBDEFHIKLMNPRU";
const ROUND = "oOcCeGQ0";
const BARRED = "TEFZ";

/** One handle per face-level number: where it sits, which way a unit of the number moves it, and what it writes. */
export function dialsFor(F, glyphs, line, fit) {
  const f = fit;
  const at = (pred) => line.items.find((it) => pred(glyphs[it.g].ch, it));
  const dials = [];
  const rail = (i) => ({ x: -170, y: (-F.C + (i * F.C) / 7) * f });
  const add = (label, to, x, y, ax, ay, fallbackIndex) => {
    const p = x === null ? rail(fallbackIndex) : { x, y };
    dials.push({ label, to: `param.${to}`, x: p.x, y: p.y, ax, ay });
  };
  const tx = F.tan;

  const right = WORD_W + 110;
  dials.push({ label: "x-height", to: "param.xHeight", x: right, y: -F.x * f, ax: 0, ay: -f });
  dials.push({ label: "cap height", to: "param.capHeight", x: right, y: -F.C * f, ax: 0, ay: -f });
  dials.push({ label: "ascender", to: "param.ascender", x: right + 260, y: -F.A * f, ax: 0, ay: -f });
  dials.push({ label: "descender", to: "param.descender", x: right, y: -F.D * f, ax: 0, ay: -f });

  const stemG = at((ch) => LEFT_STEM.includes(ch));
  const off = (it) => glyphs[it.g].lsb + F.serif * F.s * 1.2;
  const midY = F.x / 2;
  if (stemG) add("stem", "stem", (stemG.x + off(stemG) + F.s + midY * tx) * f, -midY * f, f, 0);
  else add("stem", "stem", null, 0, f, 0, 0);
  if (stemG) add("serif", "serif", (stemG.x + glyphs[stemG.g].lsb + tx * F.t) * f, -F.t * 0.5 * f, -F.s * 1.2 * f, 0);
  else add("serif", "serif", null, 0, -F.s * 1.2 * f, 0, 1);

  const roundG = at((ch) => ROUND.includes(ch));
  if (roundG) {
    const g = glyphs[roundG.g];
    const top = (/[a-z]/.test(g.ch) ? F.x : F.C) + F.o;
    const cx = roundG.x + (g.lsb + g.x1) / 2 + top * tx;
    add("roundness", "roundness", cx * f, -top * f, 500, 0);
    add("overshoot", "overshoot", (roundG.x + (g.lsb + g.x1) / 2 - F.o * tx) * f, F.o * f, 0, f);
  } else {
    add("roundness", "roundness", null, 0, 500, 0, 2);
    add("overshoot", "overshoot", null, 0, 0, f, 3);
  }

  const barG = at((ch) => BARRED.includes(ch));
  if (barG) add("contrast", "contrast", (barG.x + glyphs[barG.g].lsb + F.s * 1.6 + (F.C - F.t) * tx) * f, -(F.C - F.t) * f, 0, -F.s * f);
  else {
    const hG = at((ch) => ch === "H");
    if (hG) add("contrast", "contrast", (hG.x + glyphs[hG.g].adv / 2 + F.C * 0.5 * tx) * f, -(F.C * 0.52 - F.t / 2) * f, 0, (-F.s / 2) * f);
    else add("contrast", "contrast", null, 0, 0, -F.s * f, 4);
  }

  const first = line.items.find((it) => glyphs[it.g].ch !== " ");
  if (first) {
    const g = glyphs[first.g];
    add("width", "width", (first.x + g.x1 + midY * tx) * f, -midY * f, (((g.x1 - g.lsb) / F.w) * f) || f, 0);
  } else add("width", "width", null, 0, f, 0, 5);

  dials.push({ label: "slant", to: "param.slant", x: (-170 + F.A * tx) * f, y: -F.A * f, ax: F.A * (1 + tx * tx) * (Math.PI / 180) * f, ay: 0 });

  if (line.items.length > 1) add("bearing", "bearing", (line.items[1].x + tx * F.x * 0.8) * f, -F.x * 0.8 * f, 2 * f, 0);
  else add("bearing", "bearing", null, 0, 2 * f, 0, 6);
  add("tracking", "tracking", (line.width + 90) * f, 70 * f, Math.max(line.items.length, 1) * f, 0);
  return dials;
}
