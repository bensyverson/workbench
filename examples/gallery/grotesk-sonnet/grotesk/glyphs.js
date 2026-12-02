import { buildAll, nodesOf } from "./geometry.js";

const q = (s) => "\"" + String(s).replace(/\\/g, "\\\\").replace(/"/g, "\\\"") + "\"";
const num = (v) => String(Math.round(v * 100) / 100);

export function glyphsFile({ record }) {
  const { face: f, glyphs } = buildAll(record);
  const out = [];
  out.push("{", ".appVersion = \"3151\";", "familyName = " + q(record.name) + ";");
  out.push("fontMaster = (", "{", "ascender = " + num(f.ascender) + ";", "capHeight = " + num(f.capHeight) + ";", "descender = " + num(f.descender) + ";", "id = m01;", "xHeight = " + num(f.xHeight) + ";", "}", ");");
  out.push("glyphs = (");
  glyphs.forEach((g, gi) => {
    out.push("{", "glyphname = " + q(g.name) + ";", "layers = (", "{", "layerId = m01;", "paths = (");
    g.paths.forEach((p, pi) => {
      out.push("{", "closed = 1;", "nodes = (");
      const nodes = nodesOf(p);
      nodes.forEach((n, ni) => out.push(q(num(n.x) + " " + num(n.y) + " " + n.type) + (ni < nodes.length - 1 ? "," : "")));
      out.push(");", "}" + (pi < g.paths.length - 1 ? "," : ""));
    });
    out.push(");", "width = " + num(g.advance) + ";", "}", ");");
    const cp = g.name.codePointAt(0).toString(16).toUpperCase().padStart(4, "0");
    out.push("unicode = " + cp + ";", "}" + (gi < glyphs.length - 1 ? "," : ""));
  });
  out.push(");", "unitsPerEm = 1000;", "versionMajor = 1;", "versionMinor = 0;", "}");
  const text = out.join("\n") + "\n";
  return { name: record.name + ".glyphs", type: "text/plain", bytes: new TextEncoder().encode(text) };
}
