// The two file actions: the face as a Glyphs 2 style .glyphs file (one master, closed paths, kerning by glyph name),
// and the specimen as an SVG. Both read the run's state, so they export what the page shows.
import { fromPathData } from "./prims.js";

const num = (v) => String(Math.round(v * 10) / 10);
const q = (t) => (/^[A-Za-z0-9_]+$/.test(t) ? t : `"${String(t).replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`);
const hex = (ch) => ch.codePointAt(0).toString(16).toUpperCase().padStart(4, "0");

function glyphBlock(g) {
  const out = ["{", `glyphname = ${q(g.name)};`, "layers = (", "{", "layerId = m01;", "paths = ("];
  const paths = fromPathData(g.d);
  paths.forEach((nodes, i) => {
    out.push("{", "closed = 1;", "nodes = (");
    nodes.forEach((n, k) => out.push(`"${num(n.x)} ${num(n.y)} ${n.type}"${k < nodes.length - 1 ? "," : ""}`));
    out.push(");", "}" + (i < paths.length - 1 ? "," : ""));
  });
  out.push(");", `width = ${num(g.adv)};`, "}", ");");
  if (g.ch !== "") out.push(`unicode = ${hex(g.ch)};`);
  out.push("},");
  return out;
}

function kerningBlock(s) {
  const byLeft = new Map();
  for (const k of s.kerns) {
    const [l, r] = Array.from(k.pair);
    const ln = s.glyphs.find((g) => g.ch === l)?.name, rn = s.glyphs.find((g) => g.ch === r)?.name;
    if (ln === undefined || rn === undefined) continue;
    if (!byLeft.has(ln)) byLeft.set(ln, []);
    byLeft.get(ln).push(`${q(rn)} = ${num(k.value)};`);
  }
  const out = ["kerning = {", "m01 = {"];
  for (const [l, rows] of byLeft) out.push(`${q(l)} = {`, ...rows, "};");
  out.push("};", "};");
  return out;
}

export function glyphsFile({ state }) {
  const f = state.face;
  const out = [
    "{", '.appVersion = "1361";', ".formatVersion = 2;", `familyName = ${q(state.name)};`,
    "fontMaster = (", "{", `ascender = ${num(f.ascender)};`, `capHeight = ${num(f.capHeight)};`, `descender = ${num(f.descender)};`,
    "id = m01;", 'name = "Regular";', `xHeight = ${num(f.xHeight)};`, "}", ");",
    "glyphs = (", ...state.glyphs.flatMap(glyphBlock), ");",
    ...kerningBlock(state),
    `unitsPerEm = ${num(f.unitsPerEm)};`, "versionMajor = 1;", "versionMinor = 0;", "}",
  ];
  return { name: `${state.name}.glyphs`, type: "text/plain", bytes: new TextEncoder().encode(out.join("\n") + "\n") };
}

export function specimenSvg({ state }) {
  const f = state.specFit;
  const w = 12400, h = 7900;
  const paths = state.spec.map((it) => `<path d="${state.glyphs[it.g].d}" transform="translate(${num(100 + it.x * f)} ${it.y}) scale(${f} ${-f})"/>`).join("\n");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w / 10}" height="${h / 10}">\n<rect width="${w}" height="${h}" fill="#fbfaf6"/>\n<g fill="#1d1d1b">\n${paths}\n</g>\n</svg>\n`;
  return { name: `${state.name}-specimen.svg`, type: "image/svg+xml", bytes: new TextEncoder().encode(svg) };
}
