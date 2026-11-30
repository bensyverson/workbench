// Draws two hand-placed panels (a data table, a diagnostics list) as PNGs, with the problems a preview would
// list. There is no layout solver here: the boxes are written out. Verbs: panels, reading, score, sizes.
// Spike code.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { inflateSync } from "node:zlib";
import { shot } from "./browser.js";
import { canvas, parseBdf, PALETTE } from "./draw.js";
import { split, truncate, width, wrap } from "./estimate.js";
import { deflated, png, scanlines } from "./png.js";

/** @import { Color, Font, Rect } from "./draw.js" */

/** Menlo, the first face of the page's code stack on this machine, at the page's code size. */
const SIZE = 11;
const ADVANCE = 0.60205;
const METRICS = { table: {}, narrow: ADVANCE, wide: 1, emoji: 1.37 };
const LINE = 16;

/**
 * One box a layout placed: a name, a rect, its parent, and what it shows.
 * @typedef {Rect & { name: string, parent?: string, text?: string[], color?: Color, bg?: Color, border?: Color, right?: boolean, problems?: string[] }} Box
 */

/** @param {Box[]} boxes @param {string} name @param {number} x @param {number} y @param {number} w @param {string} text @param {Partial<Box>} [more] */
function cell(boxes, name, x, y, w, text, more = {}) {
  const t = truncate(text, METRICS, SIZE, w);
  boxes.push({ name, x, y, w, h: LINE, text: [t.text], problems: t.clipped ? [`text clipped: ${Math.ceil(width(text, METRICS, SIZE))} px in ${w}`] : [], ...more });
}

/** @returns {Box[]} */
function tablePanel() {
  /** @type {Box[]} */
  const boxes = [{ name: "panel", x: 8, y: 8, w: 344, h: 150, border: "hair" }];
  boxes.push({ name: "title", parent: "panel", x: 16, y: 14, w: 328, h: LINE, text: ["Survey: samples taken (5 of 5)"] });
  const columns = [{ key: "#", w: 24, right: true }, { key: "site", w: 118 }, { key: "east", w: 48, right: true }, { key: "north", w: 48, right: true }, { key: "worth", w: 48, right: true }];
  const rows = [
    ["1", "ridge", "40.0", "50.0", "2"],
    ["2", "dry wash, lower bend", "70.0", "20.0", "5"],
    ["3", "測量地点 B", "120.0", "30.0", "8"],
    ["4", "Ærø outcrop", "100.0", "80.0", "3"],
    ["5", "far cairn", "145.0", "70.0", "13"],
  ];
  const place = (/** @type {string} */ name, /** @type {number} */ y, /** @type {string[]} */ values, /** @type {Partial<Box>} */ more) => {
    let x = 16;
    values.forEach((v, i) => {
      cell(boxes, `${name}.${columns[i].key}`, x, y, columns[i].w, v, { parent: "panel", right: columns[i].right, ...more });
      x += columns[i].w + 8;
    });
  };
  place("head", 36, columns.map((c) => c.key), { color: "dim" });
  boxes.push({ name: "rule", parent: "panel", x: 16, y: 53, w: 318, h: 1, bg: "hair" });
  rows.forEach((row, i) => {
    if (i % 2) boxes.push({ name: `stripe${i}`, parent: "panel", x: 16, y: 56 + i * LINE, w: 318, h: LINE, bg: "fill" });
    place(`row${i + 1}`, 56 + i * LINE, row, {});
  });
  // two planted faults: a footer wider than its panel, and a box a fill share left nothing for
  boxes.push({ name: "footer", parent: "panel", x: 16, y: 138, w: 360, h: LINE, text: ["total worth 31   left to take 0"], color: "dim" });
  boxes.push({ name: "spark", parent: "panel", x: 334, y: 36, w: 0, h: LINE });
  return boxes;
}

/** @returns {Box[]} */
function diagnosticsPanel() {
  /** @type {Box[]} */
  const boxes = [{ name: "panel", x: 8, y: 8, w: 344, h: 168, border: "hair" }];
  boxes.push({ name: "title", parent: "panel", x: 16, y: 14, w: 328, h: LINE, text: ["Diagnostics (2 errors, 1 warning)"] });
  const list = [
    { code: "H011", severity: "warning", where: "tally.view.plate", message: "tally.view.plate was drawn without its reading 'done'" },
    { code: "B104", severity: "error", where: "workbench.js:41:12", message: "rename: the output's record has no field 'wroth'. Did you mean 'worth'? Its fields: at, worth" },
    { code: "N008", severity: "error", where: "scout.$.speed", message: "the param edit is outside its declaration: speed takes 5 to 80" },
  ];
  let y = 34;
  list.forEach((d, i) => {
    const lines = wrap(d.message, METRICS, SIZE, 312);
    const h = LINE * (1 + lines.length) + 4;
    boxes.push({ name: `diag${i + 1}`, parent: "panel", x: 16, y, w: 328, h, bg: "fill" });
    boxes.push({ name: `diag${i + 1}.bar`, parent: `diag${i + 1}`, x: 16, y, w: 3, h, bg: d.severity === "error" ? "red" : "hair" });
    cell(boxes, `diag${i + 1}.code`, 24, y + 2, 40, d.code, { parent: `diag${i + 1}` });
    cell(boxes, `diag${i + 1}.where`, 72, y + 2, 264, d.where, { parent: `diag${i + 1}`, color: "dim" });
    boxes.push({ name: `diag${i + 1}.message`, parent: `diag${i + 1}`, x: 24, y: y + 2 + LINE, w: 312, h: LINE * lines.length, text: lines });
    y += h + 4;
  });
  return boxes;
}

/** What the layout would report: its own clipped text, a box outside its parent, a box with no area. @param {Box[]} boxes */
function problems(boxes) {
  /** @type {Array<{ box: Box, what: string }>} */
  const out = [];
  for (const b of boxes) {
    for (const what of b.problems ?? []) out.push({ box: b, what });
    const p = boxes.find((o) => o.name === b.parent);
    if (p && (b.x < p.x || b.y < p.y || b.x + b.w > p.x + p.w || b.y + b.h > p.y + p.h)) out.push({ box: b, what: `overflows ${p.name} by ${Math.max(b.x + b.w - p.x - p.w, b.y + b.h - p.y - p.h)} px` });
    if (b.w <= 0 || b.h <= 0) out.push({ box: b, what: `zero size (${b.w} x ${b.h})` });
  }
  return out;
}

/** The text form: every box, then every problem. @param {Box[]} boxes */
const report = (boxes) => [
  ...boxes.map((b) => `${b.name} @${b.x},${b.y} ${b.w}x${b.h}${b.text ? ` ${JSON.stringify(b.text.join(" / "))}` : ""}`),
  ...problems(boxes).map((p, i) => `problem ${i + 1}: ${p.box.name}: ${p.what}`),
].join("\n");

/**
 * @param {Box[]} boxes
 * @param {Font} font
 * @param {{ width: number, height: number, scale: number, names: boolean }} options
 */
function render(boxes, font, { width: W, height: H, scale, names }) {
  const found = problems(boxes);
  const c = canvas(W, H, scale, font);
  for (const b of boxes) {
    if (b.bg) c.fill(b, b.bg);
    if (b.border) c.stroke(b, b.border);
    (b.text ?? []).forEach((line, i) => {
      const w = width(line, METRICS, SIZE);
      c.text(b.right ? b.x + b.w - w : b.x, b.y + i * LINE + 2, line, b.color ?? "ink", (g) => width(g, METRICS, SIZE));
    });
  }
  // names mode: every box outlined, containers' names beside them; the text report carries the rest
  if (names) {
    for (const b of boxes) c.stroke(b, "blue", true);
    for (const b of boxes.filter((o) => !o.name.includes(".") && o.name !== "spark" && !o.name.startsWith("stripe"))) c.text(W - 62, b.y, b.name, "blue");
  }
  // each problem's box is outlined in red and numbered as in the text report
  found.forEach((p, i) => {
    const b = p.box;
    // outside the box, so the outline never covers what the box shows
    const seen = { x: b.x - 1, y: b.y - 1, w: Math.max(b.w, 1) + 2, h: b.h + 2 };
    c.stroke(seen, "red");
    const tag = String(i + 1);
    const at = { x: Math.min(seen.x + seen.w, W - tag.length * 6 - 2), y: b.y, w: tag.length * 6 + 2, h: 13 };
    c.fill(at, "red");
    c.text(at.x + 1, at.y, tag, "paper");
  });
  return c.image();
}

/** The same boxes as absolutely placed HTML, for a screenshot to set beside the PNG. @param {Box[]} boxes @param {number} W @param {number} H */
function html(boxes, W, H) {
  const rgb = (/** @type {Color} */ c) => `rgb(${PALETTE[c].join(",")})`;
  const esc = (/** @type {string} */ s) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;");
  return `<!doctype html><meta charset="utf-8"><body style="margin:0;overflow:hidden;width:${W}px;height:${H}px;background:#fff">${boxes.map((b) => `<div style="position:absolute;left:${b.x}px;top:${b.y}px;width:${b.w}px;height:${b.h}px;box-sizing:border-box;font:400 ${SIZE}px/${LINE}px Menlo;font-variant-ligatures:none;white-space:pre;overflow:${b.text ? "hidden" : "visible"};text-align:${b.right ? "right" : "left"};color:${rgb(b.color ?? "ink")};${b.bg ? `background:${rgb(b.bg)};` : ""}${b.border ? `border:1px solid ${rgb(b.border)};` : ""}">${esc((b.text ?? []).join("\n"))}</div>`).join("")}`;
}

/** A small seeded generator, so the reading test is the same on every run. */
function random(/** @type {number} */ seed) {
  let s = seed;
  return (/** @type {number} */ n) => { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return (s >>> 8) % n; };
}

/** Lines an agent cannot guess: no words, many look-alikes. @param {number} seed */
function readingLines(seed) {
  const next = random(seed);
  const alike = ["0OoQ", "1lI|i!", "5S$s", "2Zz", "8B&", "6Gb", "9gqp", "cea", "uvwy", "nmhr", ".,:;", "'`\"", "-_~=", "()[]{}<>", "/\\"];
  return Array.from({ length: 10 }, () => Array.from({ length: 4 }, () => Array.from({ length: 6 }, () => { const set = alike[next(alike.length)]; return set[next(set.length)]; }).join("")).join(" "));
}

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { font: { type: "string" }, out: { type: "string" }, scale: { type: "string", default: "2" }, seed: { type: "string", default: "1" }, names: { type: "boolean", default: false }, web: { type: "boolean", default: false }, answers: { type: "string" } },
});
const verb = positionals[0];
if (!values.font || !values.out || !["panels", "reading", "score", "sizes"].includes(verb ?? "")) {
  console.error("usage: node scripts/preview-spike/picture.js panels|reading|score|sizes --font <file.bdf> --out <dir> [--scale 2] [--names] [--web] [--seed 1] [--answers <file>]");
  process.exit(2);
}
const font = parseBdf(readFileSync(values.font, "utf8"));
const scale = Number(values.scale);
const out = values.out;
mkdirSync(out, { recursive: true });
/** The picture holds every box, so nothing is off its edge. @param {Box[]} boxes */
const extent = (boxes) => ({ boxes, width: Math.max(...boxes.map((b) => b.x + b.w)) + 24, height: Math.max(...boxes.map((b) => b.y + b.h)) + 8 });
const PANELS = { table: extent(tablePanel()), diagnostics: extent(diagnosticsPanel()) };

if (verb === "panels") {
  for (const [name, p] of Object.entries(PANELS)) {
    const image = render(p.boxes, font, { width: p.width, height: p.height, scale, names: values.names });
    const file = join(out, `${name}${values.names ? "-names" : ""}@${scale}x.png`);
    writeFileSync(file, png(image, await deflated(scanlines(image))));
    writeFileSync(join(out, `${name}.txt`), `${report(p.boxes)}\n`);
    console.log(`${file} ${image.width}x${image.height}`);
    if (values.web) shot(html(p.boxes, p.width, p.height), { width: p.width, height: p.height, out: join(out, `${name}-webkit@1x.png`) });
  }
} else if (verb === "reading") {
  const lines = readingLines(Number(values.seed));
  const c = canvas(174, lines.length * LINE + 8, scale, font);
  lines.forEach((l, i) => c.text(6, 5 + i * LINE, l, "ink"));
  const image = c.image();
  writeFileSync(join(out, `reading-${values.seed}@${scale}x.png`), png(image, await deflated(scanlines(image))));
  writeFileSync(join(out, `reading-${values.seed}.answers`), `${lines.join("\n")}\n`);
  console.log(`wrote reading-${values.seed}@${scale}x.png ${image.width}x${image.height} to ${out}`);
} else if (verb === "score") {
  const truth = readingLines(Number(values.seed));
  const read = readFileSync(/** @type {string} */ (values.answers), "utf8").split("\n");
  let right = 0, total = 0;
  /** @type {Record<string, number>} */
  const confused = {};
  truth.forEach((line, i) => {
    split(line.replaceAll(" ", "")).forEach((ch, j) => {
      const got = (read[i] ?? "").replaceAll(" ", "")[j] ?? "?";
      total++;
      if (got === ch) right++; else confused[`${ch}->${got}`] = (confused[`${ch}->${got}`] ?? 0) + 1;
    });
  });
  console.log(`${right} of ${total} characters read right; misread: ${Object.entries(confused).map(([k, v]) => `${k} x${v}`).join(", ") || "none"}`);
} else {
  for (const [name, p] of Object.entries(PANELS)) {
    const image = render(p.boxes, font, { width: p.width, height: p.height, scale, names: values.names });
    const raw = scanlines(image);
    const small = png(image, await deflated(raw));
    const idat = Buffer.from(small).indexOf("IDAT");
    const back = inflateSync(small.subarray(idat + 4, idat + 4 + Buffer.from(small).readUInt32BE(idat - 4)));
    console.log(`${name} ${image.width}x${image.height}: stored ${png(image).length} bytes, CompressionStream ${small.length} bytes; node:zlib reads the scanlines back ${back.equals(Buffer.from(raw)) ? "identical" : "DIFFERENT"}; stored form too: ${Buffer.from(inflateSync(png(image).subarray(Buffer.from(png(image)).indexOf("IDAT") + 4, -16))).equals(Buffer.from(raw)) ? "identical" : "DIFFERENT"}`);
  }
  // the font as a shipped module might hold it: one byte per row for glyphs up to 8 px wide, base64
  const subsets = /** @type {Array<[string, Array<[number, number]>]>} */ ([
    ["ASCII", [[32, 126]]],
    ["ASCII, Latin-1, Latin Extended-A, Greek, Cyrillic, punctuation, arrows, math, box drawing", [[32, 126], [160, 383], [0x370, 0x45f], [0x2010, 0x2044], [0x2190, 0x21ff], [0x2200, 0x22ff], [0x2500, 0x25ff]]],
    ["every glyph in the file", [[0, 0x10ffff]]],
  ]);
  console.log(`font ${font.width}x${font.height}, ${font.glyphs.size} glyphs`);
  for (const [name, ranges] of subsets) {
    const chosen = [...font.glyphs].filter(([cp]) => ranges.some(([lo, hi]) => cp >= lo && cp <= hi));
    const bytes = Buffer.from(chosen.flatMap(([, rows]) => rows));
    const index = Buffer.from(chosen.flatMap(([cp]) => [cp >> 8, cp & 255]));
    console.log(`  ${name}: ${chosen.length} glyphs, ${bytes.length} bytes of rows, ${bytes.toString("base64").length + index.toString("base64").length} characters as base64 with a code point index`);
  }
}
